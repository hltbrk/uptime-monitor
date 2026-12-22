use laravel::db::{Transaction, col};

/// One row per monitor and UTC day: what is left of a day's checks once they are pruned, so the
/// status page's 90 days outlive the 30 days of raw checks.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("daily_uptime", |table| {
            table.foreign_id("monitor_id").constrained().cascade_on_delete();
            table.date("date");
            table.integer("checks");
            table.integer("ok");

            table.primary(["monitor_id", "date"]);
            // Only days that had checks are summarised; "no data" is a missing row, not 0 of 0.
            table.check(
                "daily_uptime_counts_check",
                col("checks").gt(0) & col("ok").ge(0) & col("ok").le(col("checks")),
            );
        })
        .await
}
