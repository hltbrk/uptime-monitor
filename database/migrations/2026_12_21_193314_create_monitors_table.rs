use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("monitors", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("url").length(2048);
            table.enumeration("method", ["GET", "HEAD"]).default("GET");
            table.integer("interval_seconds").default(60);
            table.integer("timeout_ms").default(5000);
            table.integer("expected_status").default(200);
            table.boolean("is_active").default(true);
            table
                .enumeration("status", ["pending", "up", "down"])
                .default("pending");
            table.timestamp_tz("last_checked_at").nullable();
            // NOT NULL so the "due checks" query never handles NULL. No DB default: the app writes it with
            // laravel::now(), which honours test time travel.
            table.timestamp_tz("next_check_at");
            table.timestamps_tz();

            // Mirrors Monitor::INTERVALS: the scheduler ticks every 30 s, so only multiples of it are allowed.
            table.check(
                "monitors_interval_seconds_check",
                col("interval_seconds").is_in([30, 60, 120, 300, 600]),
            );
            table.check(
                "monitors_timeout_ms_check",
                col("timeout_ms").ge(100) & col("timeout_ms").le(30_000),
            );

            table.index(["is_active", "next_check_at"]);
        })
        .await
}
