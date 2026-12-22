use laravel::db::{Transaction, col};

/// Mirrors the monitor forms' rules so a writer that skips them (a seeder, a console command, raw SQL)
/// still can't store a monitor the checker can't use. `starts_with` compiles to `ilike` on PostgreSQL,
/// matching the form's case-insensitive scheme check.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("monitors", |table| {
            table.check(
                "monitors_expected_status_check",
                col("expected_status").ge(100) & col("expected_status").le(599),
            );
            table.check(
                "monitors_url_scheme_check",
                col("url").starts_with("http://") | col("url").starts_with("https://"),
            );
        })
        .await
}
