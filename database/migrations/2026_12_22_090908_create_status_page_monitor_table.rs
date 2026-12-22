use laravel::db::{Transaction, col};

/// A status page lists only its owner's monitors. The join row carries the owner, and two composite
/// foreign keys make the page's owner and the monitor's owner the same user, whoever writes the row.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.unique(["id", "user_id"]);
        })
        .await?;

    tx.schema()
        .create("status_page_monitor", |table| {
            table.foreign_id("status_page_id");
            table.foreign_id("monitor_id");
            table.foreign_id("user_id");
            table.integer("position");

            table.primary(["status_page_id", "monitor_id"]);
            table
                .foreign(["status_page_id", "user_id"])
                .references("status_pages", ["id", "user_id"])
                .cascade_on_delete();
            table
                .foreign(["monitor_id", "user_id"])
                .references("monitors", ["id", "user_id"])
                .cascade_on_delete();
            table.index(["monitor_id"]);
            table.check("status_page_monitor_position_check", col("position").ge(0));
        })
        .await?;

    // Deferred, so reordering can swap two positions inside one transaction. The schema builder's
    // unique indexes can't be deferred, so this is raw PostgreSQL...
    tx.query(
        "ALTER TABLE status_page_monitor ADD CONSTRAINT status_page_monitor_position_unique \
         UNIQUE (status_page_id, position) DEFERRABLE INITIALLY DEFERRED",
    )
    .statement()
    .await?;

    Ok(())
}
