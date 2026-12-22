use std::sync::{Arc, Mutex};

use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

use app::models::{Check, Monitor, User};

fn at(time: &str) -> Timestamp {
    time.parse().expect("a valid timestamp")
}

async fn check(monitor: &Monitor, checked_at: &str, ok: bool, response_ms: i32) -> laravel::Result<()> {
    let checked_at = at(checked_at);
    let factory = Check::factory().for_(Check::monitor, monitor);
    let factory = if ok { factory } else { factory.failed() };
    factory
        .state(move |check, _| check.checked_at(checked_at).response_ms(response_ms))
        .create()
        .await?;
    Ok(())
}

/// Every SQL statement this test's application runs from here on.
fn record_queries() -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    db::listen(move |query| sink.lock().unwrap().push(query.sql.to_string()));
    seen
}

#[laravel::test]
async fn the_dashboard_shows_each_monitors_last_24_hours(app: Application) -> laravel::Result<()> {
    let now = at("2026-12-22T12:00:00Z");
    app.travel_to(now);
    let user = User::factory().create().await?;
    let busy = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let quiet = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let foreign = Monitor::factory().create().await?;

    check(&busy, "2026-12-22T11:59:00Z", true, 100).await?;
    check(&busy, "2026-12-22T06:00:00Z", true, 300).await?;
    check(&busy, "2026-12-21T12:00:01Z", true, 200).await?;
    // A failure counts against uptime, but its response time stays out of the average.
    check(&busy, "2026-12-22T10:00:00Z", false, 5).await?;
    // Exactly 24 hours ago is outside, as on the detail page.
    check(&busy, "2026-12-21T12:00:00Z", false, 999).await?;
    check(&foreign, "2026-12-22T11:00:00Z", true, 50).await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("monitors", 2)
        .has_count("summaries", 2)
        .equals(
            &format!("summaries.{}", busy.id),
            json!({ "uptime": { "checks": 4, "ok": 3, "percent": 75.0 }, "avg_ms": 200 }),
        )
        .equals(
            &format!("summaries.{}", quiet.id),
            json!({ "uptime": { "checks": 0, "ok": 0, "percent": null }, "avg_ms": null }),
        )
        .missing(&format!("summaries.{}", foreign.id));

    Ok(())
}

#[laravel::test]
async fn the_summary_agrees_with_the_detail_pages_uptime(app: Application) -> laravel::Result<()> {
    let now = at("2026-12-22T12:00:00Z");
    app.travel_to(now);
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    for minute in 0..30 {
        let time = format!("2026-12-22T11:{minute:02}:00Z");
        check(&monitor, &time, minute % 7 != 0, 100 + minute).await?;
    }
    check(&monitor, "2026-12-20T11:00:00Z", false, 100).await?;

    let summaries = Check::day_summaries(user.id, now).await?;
    let detail = Check::uptime(monitor.id, now).await?;

    assert_eq!(summaries[&monitor.id].uptime, detail.day);
    assert_eq!(detail.day.checks, 30);

    Ok(())
}

#[laravel::test]
async fn the_dashboard_runs_the_same_queries_for_one_monitor_or_many(app: Application) -> laravel::Result<()> {
    let one = User::factory().create().await?;
    let many = User::factory().create().await?;
    let mine = Monitor::factory().for_(Monitor::user, &one).create().await?;
    check(&mine, "2026-12-22T11:00:00Z", true, 100).await?;
    for _ in 0..8 {
        let monitor = Monitor::factory().for_(Monitor::user, &many).create().await?;
        check(&monitor, "2026-12-22T11:00:00Z", true, 100).await?;
    }
    app.travel_to(at("2026-12-22T12:00:00Z"));

    let seen = record_queries();
    app.get("/dashboard").acting_as(&one).await.assert_ok();
    let for_one = seen.lock().unwrap().len();
    seen.lock().unwrap().clear();
    app.get("/dashboard")
        .acting_as(&many)
        .await
        .assert_inertia()
        .has_count("summaries", 8);
    let for_many = seen.lock().unwrap().len();

    assert_eq!(
        for_one,
        for_many,
        "query count grows with monitors: {:?}",
        seen.lock().unwrap()
    );

    Ok(())
}

#[laravel::test]
async fn the_live_reload_of_monitors_skips_the_summary_query(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    Monitor::factory().for_(Monitor::user, &user).create().await?;
    let page = app.get("/dashboard").acting_as(&user).await.assert_inertia();

    let seen = record_queries();
    page.reload_only(&["monitors"])
        .await
        .has("monitors")
        .missing("summaries");

    assert!(
        !seen.lock().unwrap().iter().any(|sql| sql.contains("LEFT JOIN checks")),
        "the summary query ran"
    );

    Ok(())
}
