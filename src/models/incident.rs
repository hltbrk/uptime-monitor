use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::models::Monitor;

/// Why an incident closed. Only `Recovered` says the outage ended; the others say we stopped
/// measuring it the same way, so nobody is told it is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum IncidentResolution {
    Recovered,
    SettingsChanged,
    Paused,
}

/// An outage: opened when a monitor goes down, closed when it comes back up or stops being measured
/// as it was. The `incidents_one_open_per_monitor` index keeps at most one open per monitor.
#[model]
pub struct Incident {
    pub id: u64,
    pub monitor_id: u64,
    pub started_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub resolution: Option<IncidentResolution>,
    pub cause: String,

    #[belongs_to]
    pub monitor: BelongsTo<Monitor>,
}

impl Incident {
    /// The monitor's open incident, if any. Callers hold the monitor's row lock, so the answer
    /// stays true until they commit.
    pub async fn open_for(monitor: &Monitor) -> laravel::Result<Option<Incident>> {
        Incident::query()
            .filter(Incident::monitor_id.eq(monitor.id))
            .filter(Incident::resolved_at.is_null())
            .first()
            .await
    }

    /// Close the monitor's open incident, and return it if there was one.
    pub async fn close_for(
        monitor: &Monitor,
        at: Timestamp,
        resolution: IncidentResolution,
    ) -> laravel::Result<Option<Incident>> {
        let Some(mut incident) = Incident::open_for(monitor).await? else {
            return Ok(None);
        };
        update!(incident {
            resolved_at: at,
            resolution,
        })
        .await?;

        Ok(Some(incident))
    }

    /// How long the outage lasted, or has lasted until `now` while it is still open.
    pub fn duration(&self, now: Timestamp) -> SignedDuration {
        self.resolved_at.unwrap_or(now).duration_since(self.started_at)
    }
}

#[factory(Incident)]
pub struct IncidentFactory;

impl IncidentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Incident> {
        create!(Incident {
            monitor: Monitor::factory(),
            started_at: fake.past(1.day()),
            cause: "HTTP 500",
        })
    }

    pub fn resolved(self) -> Self {
        self.state(|incident, _| {
            incident
                .resolved_at(laravel::now())
                .resolution(IncidentResolution::Recovered)
        })
    }
}
