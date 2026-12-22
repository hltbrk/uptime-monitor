use laravel::db::Transaction;

/// The forms lowercase emails (`#[transform(lowercase)]`), but any other writer (a seeder, a console
/// command, raw SQL) could still store `Ada@x.com` beside `ada@x.com`. This makes the database refuse it.
/// The schema builder only indexes plain columns, so the expression index is raw PostgreSQL.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE UNIQUE INDEX users_email_lower_unique ON users (lower(email))")
        .statement()
        .await?;

    Ok(())
}
