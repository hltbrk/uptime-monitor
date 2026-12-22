use laravel::db::{Transaction, col};

/// A check must end before the next one is due (AGENTS 2.1): the longest request plus a 5 s margin
/// for the queue wait and the write fits inside the interval. Mirrors `Monitor::max_timeout_ms`;
/// the 30 s cap is the form's `max_value(30_000)`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.check(
                "monitors_timeout_fits_interval_check",
                col("timeout_ms").le(col("interval_seconds") * 1000 - 5000),
            );
        })
        .await
}
