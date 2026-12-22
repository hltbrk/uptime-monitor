use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("status_pages", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // The public URL is /status/{slug}; varchar(64) caps the length, the CHECK below the shape.
            table.string("slug").length(64).unique();
            table.string("title");
            table.boolean("is_public").default(false);
            table.timestamps_tz();

            // Target of status_page_monitor's (status_page_id, user_id) foreign key.
            table.unique(["id", "user_id"]);
        })
        .await?;

    // Mirrors StatusPage::SLUG_PATTERN. The schema builder's checks have no regex operator.
    tx.query(
        "ALTER TABLE status_pages ADD CONSTRAINT status_pages_slug_format_check \
         CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) >= 3)",
    )
    .statement()
    .await?;

    Ok(())
}
