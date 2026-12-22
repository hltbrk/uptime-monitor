use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("incidents", |table| {
            table.id();
            table.foreign_id("monitor_id").constrained().cascade_on_delete();
            table.timestamp_tz("started_at");
            table.timestamp_tz("resolved_at").nullable();
            table.string("cause");

            table.index(["monitor_id", "started_at"]);
        })
        .await
}
