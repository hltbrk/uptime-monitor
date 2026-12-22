use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use app::jobs::PruneChecks;
use app::models::{Check, Monitor, Pruned, PublicStatusPage, StatusPage, User};

fn at(time: &str) -> Timestamp {
    time.parse().expect("a valid timestamp")
}

async fn check(monitor: &Monitor, checked_at: &str, ok: bool) -> laravel::Result<()> {
    let checked_at = at(checked_at);
    let factory = Check::factory().for_(Check::monitor, monitor);
    let factory = if ok { factory } else { factory.failed() };
    factory
        .state(move |check, _| check.checked_at(checked_at))
        .create()
        .await?;
    Ok(())
}

async fn summaries() -> laravel::Result<Vec<(String, i32, i32)>> {
    #[derive(db::FromRow)]
    struct Row {
        date: String,
        checks: i32,
        ok: i32,
    }
    let rows: Vec<Row> = db::query!("SELECT date::text AS date, checks, ok FROM daily_uptime ORDER BY date")
        .select_as()
        .await?;
    Ok(rows.into_iter().map(|row| (row.date, row.checks, row.ok)).collect())
}

async fn remaining() -> laravel::Result<Vec<Timestamp>> {
    let checks = Check::query().order_by(Check::checked_at).get().await?;
    Ok(checks.into_iter().map(|check| check.checked_at).collect())
}

/// One monitor with checks around the 30 day line, as of 00:10 UTC on 22 December.
async fn history(app: &Application) -> laravel::Result<Monitor> {
    app.travel_to(at("2026-12-22T00:10:00Z"));
    let monitor = Monitor::factory().create().await?;
    check(&monitor, "2026-11-15T12:00:00Z", true).await?;
    check(&monitor, "2026-11-21T23:59:59Z", false).await?;
    check(&monitor, "2026-11-21T08:00:00Z", true).await?;
    check(&monitor, "2026-11-22T00:00:00Z", true).await?;
    check(&monitor, "2026-12-21T23:59:59Z", true).await?;
    check(&monitor, "2026-12-22T00:05:00Z", false).await?;
    Ok(monitor)
}

#[laravel::test]
async fn finished_days_are_summarized_and_old_checks_go(app: Application) -> laravel::Result<()> {
    history(&app).await?;

    app.job(PruneChecks).await.assert_succeeded();

    assert_eq!(
        summaries().await?,
        vec![
            ("2026-11-15".to_owned(), 1, 1),
            ("2026-11-21".to_owned(), 2, 1),
            ("2026-11-22".to_owned(), 1, 1),
            ("2026-12-21".to_owned(), 1, 1),
        ],
        "every finished day, and today not yet"
    );
    assert_eq!(
        remaining().await?,
        vec![
            at("2026-11-22T00:00:00Z"),
            at("2026-12-21T23:59:59Z"),
            at("2026-12-22T00:05:00Z")
        ],
        "30 full days kept besides today, cut at a day boundary"
    );

    Ok(())
}

#[laravel::test]
async fn a_second_run_finds_nothing_to_do(app: Application) -> laravel::Result<()> {
    history(&app).await?;

    let first = db::transaction(async |_| Check::summarize_and_prune(laravel::now().timestamp()).await).await?;
    let second = db::transaction(async |_| Check::summarize_and_prune(laravel::now().timestamp()).await).await?;

    assert_eq!(
        first,
        Pruned {
            days_summarized: 4,
            checks_deleted: 3
        }
    );
    assert_eq!(
        second,
        Pruned {
            days_summarized: 0,
            checks_deleted: 0
        }
    );

    // The next night summarises one more day and reads nothing older.
    app.travel_to(at("2026-12-23T00:10:00Z"));
    let third = db::transaction(async |_| Check::summarize_and_prune(laravel::now().timestamp()).await).await?;
    assert_eq!(third.days_summarized, 1);
    assert_eq!(summaries().await?.last(), Some(&("2026-12-22".to_owned(), 1, 0)));

    Ok(())
}

#[laravel::test]
async fn checks_without_a_summary_are_never_deleted(app: Application) -> laravel::Result<()> {
    history(&app).await?;
    app.job(PruneChecks).await.assert_succeeded();

    // A check older than the newest summary arrives late (a restored backup, say): it is past the
    // retention line, but its day has no summary, so it stays.
    let monitor = Monitor::query().first().await?.expect("the monitor");
    check(&monitor, "2026-11-10T12:00:00Z", true).await?;
    app.job(PruneChecks).await.assert_succeeded();

    assert!(remaining().await?.contains(&at("2026-11-10T12:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn the_status_page_shows_the_same_90_days_after_pruning(app: Application) -> laravel::Result<()> {
    let monitor = history(&app).await?;
    let user = User::find_or_fail(monitor.user_id).await?;
    let page = create!(StatusPage::factory() {
        user: &user,
        slug: "acme",
        title: "Acme",
        is_public: true,
    })
    .await?;
    page.sync_monitors(&[monitor.id]).await?;
    let now = laravel::now().timestamp();

    let before = PublicStatusPage::find("acme", now).await?.expect("public");
    app.job(PruneChecks).await.assert_succeeded();
    let after = PublicStatusPage::find("acme", now).await?.expect("public");

    assert_eq!(remaining().await?.len(), 3, "old checks are gone");
    assert_eq!(before.monitors[0].days, after.monitors[0].days);
    let counted: i64 = after.monitors[0].days.iter().map(|day| day.uptime.checks).sum();
    assert_eq!(
        counted, 6,
        "every check still counted, five from summaries and today's raw"
    );

    Ok(())
}
