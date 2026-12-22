use laravel::container::Inject;
use laravel::db;
use laravel::model::{create, update};
use laravel::notification;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::events::CheckCompleted;
use crate::models::{Check, Incident, IncidentResolution, Monitor, MonitorStatus, User};
use crate::notifications::{MonitorDown, MonitorRecovered};
use crate::services::check_runner::{CheckClient, CheckResult};

#[derive(Queueable)]
pub struct RunCheck {
    pub monitor: Monitor,
    /// The scheduler tick that queued this check, so the worker's delay never moves the schedule.
    pub tick: Timestamp,
}

// No retries: a retry would be a second measurement at a later time, and the next tick checks
// again anyway because a failed run leaves next_check_at due. The timeout must outlast the
// longest HTTP timeout (30 s), and the unique lock must outlast the timeout...
#[job(tries = 1, timeout = 45.seconds(), unique_for = 60.seconds())]
impl RunCheck {
    fn unique_id(&self) -> u64 {
        self.monitor.id
    }

    async fn handle(self, client: Inject<CheckClient>) -> laravel::Result<()> {
        let planned = self.monitor;
        if !planned.is_active || !planned.is_due(self.tick) {
            return Ok(());
        }

        let result = client.run(&planned).await;
        let Some(completed) = record(&planned, self.tick, &result).await? else {
            return Ok(());
        };

        // The check is committed; the live update is a courtesy on top. A Redis outage must not
        // fail the job, since the next page load shows the stored result anyway.
        if let Err(error) = completed.publish(planned.user_id).await {
            tracing::warn!(monitor_id = planned.id, %error, "live update not published");
        }

        Ok(())
    }
}

/// Store the result unless the monitor changed while its request was in flight, and return what
/// was stored. The row lock makes a concurrent edit wait for this transaction or win before it.
pub async fn record(
    planned: &Monitor,
    tick: Timestamp,
    result: &CheckResult,
) -> laravel::Result<Option<CheckCompleted>> {
    let checked_at = laravel::now().timestamp();

    db::transaction(async |_| {
        let Some(mut monitor) = Monitor::query()
            .filter(Monitor::id.eq(planned.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };

        // A pause closes the open incident; a late result must not reopen it.
        if !monitor.is_active || !monitor.measures_like(planned) || monitor.next_check_at != planned.next_check_at {
            tracing::info!(
                monitor_id = monitor.id,
                "monitor changed during its check, result discarded"
            );
            return Ok(None);
        }
        let was = monitor.status;

        let check = create!(Check {
            monitor: &monitor,
            status_code: result.status_code(),
            response_ms: result.response_ms(),
            ok: result.is_up(),
            error: result.error(),
            checked_at,
        })
        .await?;

        let status = if result.is_up() {
            MonitorStatus::Up
        } else {
            MonitorStatus::Down
        };
        let next_check_at = monitor.next_check_after(tick);
        update!(monitor {
            status,
            last_checked_at: checked_at,
            next_check_at,
        })
        .await?;

        record_transition(&monitor, was, checked_at, result).await?;

        Ok(Some(CheckCompleted::new(&monitor, &check)))
    })
    .await
}

/// Only a change of state is news: going down opens an incident and says so once, coming back up
/// closes it and says so once. `pending -> up` is the first answer, not a recovery. Runs inside
/// `record`'s transaction under the monitor's row lock, so two checks can't both see the same
/// change, and the queued notification is only dispatched once the transaction commits.
async fn record_transition(
    monitor: &Monitor,
    was: MonitorStatus,
    at: Timestamp,
    result: &CheckResult,
) -> laravel::Result<()> {
    match (was, monitor.status) {
        (MonitorStatus::Up | MonitorStatus::Pending, MonitorStatus::Down) => {
            if Incident::open_for(monitor).await?.is_some() {
                return Ok(());
            }
            let incident = create!(Incident {
                monitor,
                started_at: at,
                cause: result.error().unwrap_or_default(),
            })
            .await?;

            let user = User::find_or_fail(monitor.user_id).await?;
            notification::to(&user)
                .queue(MonitorDown {
                    monitor: monitor.clone(),
                    incident,
                })
                .await?;
        }
        (MonitorStatus::Down, MonitorStatus::Up) => {
            let Some(incident) = Incident::close_for(monitor, at, IncidentResolution::Recovered).await? else {
                return Ok(());
            };

            let user = User::find_or_fail(monitor.user_id).await?;
            notification::to(&user)
                .queue(MonitorRecovered {
                    monitor: monitor.clone(),
                    incident,
                })
                .await?;
        }
        _ => {}
    }

    Ok(())
}
