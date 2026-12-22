use laravel::db::{Transaction, col};

/// Why an incident closed: the site came back (`recovered`), or we stopped measuring it the same way
/// (`settings_changed`, `paused`) and can't say whether the outage went on. Mirrors `IncidentResolution`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("incidents", |table| {
            // The cause is the failing check's error, which is `text` and quotes the URL (up to 2048).
            table.text("cause").change();

            table
                .enumeration("resolution", ["recovered", "settings_changed", "paused"])
                .nullable();

            // An incident is open exactly when it has no resolution.
            table.check(
                "incidents_resolution_matches_resolved_at_check",
                (col("resolved_at").is_null() & col("resolution").is_null())
                    | (col("resolved_at").is_not_null() & col("resolution").is_not_null()),
            );
            table.check(
                "incidents_resolved_after_started_check",
                col("resolved_at").is_null() | col("resolved_at").ge(col("started_at")),
            );
        })
        .await?;

    // At most one open incident per monitor, whoever writes it. The schema builder's indexes take no
    // WHERE clause, so the partial index is raw PostgreSQL.
    tx.query(
        "CREATE UNIQUE INDEX incidents_one_open_per_monitor ON incidents (monitor_id) WHERE resolved_at IS NULL",
    )
    .statement()
    .await?;

    Ok(())
}
