mod inspire;

use laravel::prelude::*;
use laravel::schedule::{self, Schedule};

use crate::jobs::{PruneChecks, RunCheck};
use crate::models::Monitor;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // Each schedule:run is its own process, so overlap locks need a store they all share...
    schedule.use_cache("database");

    schedule.command("inspire").hourly();

    // A crashed run leaves its lock behind; a minute caps how many ticks that can cost...
    schedule
        .call(dispatch_due_checks)
        .name("dispatch-due-checks")
        .every_thirty_seconds()
        .without_overlapping_for(1.minutes());

    // Ten minutes past midnight UTC: a check started just before midnight (at most 45 s) has been
    // written by then, so yesterday is complete when it is summarised...
    schedule
        .job(PruneChecks)
        .name("prune-checks")
        .daily_at("00:10")
        .without_overlapping();
}

/// The tick's whole job: find the due monitors and queue one check each. The HTTP requests run on
/// the workers, so a slow site never delays the next tick (AGENTS 2.1).
pub async fn dispatch_due_checks() -> laravel::Result<()> {
    let tick = Monitor::current_tick(laravel::now().timestamp());
    let due = Monitor::query()
        .filter(Monitor::is_active.eq(true))
        .filter(Monitor::next_check_at.lt(Monitor::due_before(tick)))
        .order_by(Monitor::next_check_at)
        .get()
        .await?;

    for monitor in due {
        RunCheck { monitor, tick }.dispatch().await?;
    }

    Ok(())
}
