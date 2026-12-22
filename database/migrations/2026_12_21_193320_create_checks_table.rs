use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("checks", |table| {
            table.id();
            table.foreign_id("monitor_id").constrained().cascade_on_delete();
            table.integer("status_code").nullable();
            table.integer("response_ms").nullable();
            table.boolean("ok");
            table.text("error").nullable();
            // The only time column: a check is written once and never updated, so no created_at/updated_at.
            table.timestamp_tz("checked_at");

            table.index(["monitor_id", "checked_at"]);
        })
        .await
}
