use laravel::db;
use laravel::queue::{Queueable, job};

use crate::models::Check;

/// The daily retention run: summarise finished days, then drop raw checks past `RETENTION_DAYS`.
/// One transaction, so checks never leave before their day's summary is committed.
#[derive(Queueable)]
pub struct PruneChecks;

#[job(tries = 3, timeout = 10.minutes())]
impl PruneChecks {
    async fn handle(self) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        let pruned = db::transaction(async |_| Check::summarize_and_prune(now).await).await?;

        tracing::info!(
            days_summarized = pruned.days_summarized,
            checks_deleted = pruned.checks_deleted,
            "checks pruned"
        );

        Ok(())
    }
}
