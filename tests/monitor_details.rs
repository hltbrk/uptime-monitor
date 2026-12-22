use std::sync::{Arc, Mutex};

use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

use app::http::handlers::monitors::INCIDENTS_PER_PAGE;
use app::models::{Check, Incident, IncidentResolution, Monitor, ResponseBucket, Uptime, User};

fn at(time: &str) -> Timestamp {
    time.parse().expect("a valid timestamp")
}

async fn healthy(monitor: &Monitor, checked_at: &str, response_ms: i32) -> laravel::Result<()> {
    let checked_at = at(checked_at);
    Check::factory()
        .for_(Check::monitor, monitor)
        .state(move |check, _| check.response_ms(response_ms).checked_at(checked_at))
        .create()
        .await?;
    Ok(())
}

async fn failed(monitor: &Monitor, checked_at: &str) -> laravel::Result<()> {
    let checked_at = at(checked_at);
    Check::factory()
        .for_(Check::monitor, monitor)
        .failed()
        .state(move |check, _| check.checked_at(checked_at))
        .create()
        .await?;
    Ok(())
}

fn bucket<'a>(chart: &'a [ResponseBucket], starts_at: &str) -> &'a ResponseBucket {
    let starts_at = at(starts_at);
    chart
        .iter()
        .find(|bucket| bucket.starts_at == starts_at)
        .expect("the bucket is in the chart")
}

#[laravel::test]
async fn the_chart_averages_healthy_responses_in_five_minute_buckets(app: Application) -> laravel::Result<()> {
    let now = at("2026-12-22T12:02:00Z");
    app.travel_to(now);
    let monitor = Monitor::factory().create().await?;
    let other = Monitor::factory().create().await?;

    healthy(&monitor, "2026-12-22T11:50:10Z", 100).await?;
    healthy(&monitor, "2026-12-22T11:54:59Z", 300).await?;
    // A failure's response time (the factory gives it one) stays out of the average.
    failed(&monitor, "2026-12-22T11:51:10Z").await?;
    let timed_out = at("2026-12-22T11:55:00Z");
    Check::factory()
        .for_(Check::monitor, &monitor)
        .timed_out()
        .state(move |check, _| check.checked_at(timed_out))
        .create()
        .await?;
    healthy(&monitor, "2026-12-22T12:01:30Z", 50).await?;
    healthy(&monitor, "2026-12-21T12:04:59Z", 999).await?;
    healthy(&other, "2026-12-22T11:50:20Z", 5000).await?;

    let chart = Check::response_buckets(monitor.id, now).await?;

    assert_eq!(chart.len(), Check::BUCKETS as usize);
    assert_eq!(
        chart[0].starts_at,
        at("2026-12-21T12:05:00Z"),
        "24 h back, the old check outside"
    );
    assert_eq!(
        chart[287].starts_at,
        at("2026-12-22T12:00:00Z"),
        "the bucket still filling"
    );
    assert!(
        chart
            .windows(2)
            .all(|pair| pair[1].starts_at == pair[0].starts_at + 5.minutes())
    );
    assert_eq!(chart.iter().map(|bucket| bucket.checks).sum::<i64>(), 5);

    let mixed = bucket(&chart, "2026-12-22T11:50:00Z");
    assert_eq!((mixed.checks, mixed.failures), (3, 1));
    assert_eq!((mixed.avg_ms, mixed.max_ms), (Some(200), Some(300)));

    let only_failures = bucket(&chart, "2026-12-22T11:55:00Z");
    assert_eq!((only_failures.checks, only_failures.failures), (1, 1));
    assert_eq!((only_failures.avg_ms, only_failures.max_ms), (None, None));

    let empty = bucket(&chart, "2026-12-22T11:45:00Z");
    assert_eq!((empty.checks, empty.failures, empty.avg_ms), (0, 0, None));

    assert_eq!(bucket(&chart, "2026-12-22T12:00:00Z").avg_ms, Some(50));

    Ok(())
}

#[laravel::test]
async fn uptime_is_the_share_of_passing_checks_per_window(app: Application) -> laravel::Result<()> {
    let now = at("2026-12-22T12:00:00Z");
    app.travel_to(now);
    let monitor = Monitor::factory().create().await?;
    let unchecked = Monitor::factory().create().await?;

    for time in ["2026-12-22T11:00:00Z", "2026-12-22T06:00:00Z", "2026-12-21T12:00:01Z"] {
        healthy(&monitor, time, 100).await?;
    }
    failed(&monitor, "2026-12-22T11:30:00Z").await?;
    for time in [
        "2026-12-21T12:00:00Z",
        "2026-12-20T00:00:00Z",
        "2026-12-17T00:00:00Z",
        "2026-12-15T12:00:01Z",
    ] {
        healthy(&monitor, time, 100).await?;
    }
    for time in ["2026-12-15T12:00:00Z", "2026-12-01T00:00:00Z"] {
        failed(&monitor, time).await?;
    }

    let uptime = Check::uptime(monitor.id, now).await?;

    assert_eq!(
        uptime.day,
        Uptime {
            checks: 4,
            ok: 3,
            percent: Some(75.0)
        }
    );
    assert_eq!(
        uptime.week,
        Uptime {
            checks: 8,
            ok: 7,
            percent: Some(87.5)
        }
    );

    let none = Check::uptime(unchecked.id, now).await?;
    assert_eq!(none.day.percent, None, "no checks is no data, not 0 % or 100 %");
    assert_eq!(none.week.percent, None);

    Ok(())
}

#[laravel::test]
async fn uptime_rounds_down_so_a_failure_never_shows_as_100(_app: Application) -> laravel::Result<()> {
    assert_eq!(Uptime::new(2880, 2879).percent, Some(99.96));
    assert_eq!(Uptime::new(100_000, 99_999).percent, Some(99.99));
    assert_eq!(Uptime::new(3, 3).percent, Some(100.0));
    assert_eq!(Uptime::new(3, 0).percent, Some(0.0));

    Ok(())
}

#[laravel::test]
async fn the_page_shows_the_chart_uptime_and_incidents_newest_first(app: Application) -> laravel::Result<()> {
    let now = at("2026-12-22T12:02:00Z");
    app.travel_to(now);
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    healthy(&monitor, "2026-12-22T11:50:10Z", 120).await?;
    failed(&monitor, "2026-12-22T11:51:10Z").await?;

    let settings_changed = create!(Incident::factory() {
        monitor: &monitor,
        started_at: at("2026-12-22T08:00:00Z"),
        resolved_at: at("2026-12-22T08:30:00Z"),
        resolution: IncidentResolution::SettingsChanged,
    })
    .await?;
    let open = create!(Incident::factory() {
        monitor: &monitor,
        started_at: at("2026-12-22T11:51:10Z"),
        cause: "HTTP 500",
    })
    .await?;

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("monitors/Show")
        .equals("monitor.id", monitor.id)
        .has("monitor.latest_check")
        .has_count("chart", Check::BUCKETS as usize)
        .equals(
            "uptime.day",
            serde_json::json!({ "checks": 2, "ok": 1, "percent": 50.0 }),
        )
        .equals("incidents.total", 2)
        .has_count("incidents.data", 2)
        .first("incidents.data", |incident| {
            incident
                .equals("id", open.id)
                .equals("resolved_at", Value::Null)
                .equals("resolution", Value::Null)
                .equals("duration_seconds", 10 * 60 + 50)
                .etc()
        })
        .scope("incidents.data.1", |incident| {
            incident
                .equals("id", settings_changed.id)
                .equals("resolution", "settings_changed")
                .equals("duration_seconds", 30 * 60)
                .etc()
        });

    Ok(())
}

#[laravel::test]
async fn incidents_page_by_ten(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let start = laravel::now().timestamp() - (30 * 24).hours();
    for day in 0..11 {
        let started_at = start + (day * 24).hours();
        create!(Incident::factory() {
            monitor: &monitor,
            started_at: started_at,
            resolved_at: started_at + 1.hours(),
            resolution: IncidentResolution::Recovered,
        })
        .await?;
    }
    let oldest = Incident::query()
        .order_by(Incident::started_at)
        .first()
        .await?
        .expect("incidents were stored");

    assert_eq!(INCIDENTS_PER_PAGE, 10);
    let path = format!("/monitors/{}", monitor.id);
    app.get(&path)
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("incidents.data", 10)
        .equals("incidents.last_page", 2);
    app.get(format!("{path}?page=2"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("incidents.data", 1)
        .equals("incidents.data.0.id", oldest.id);

    Ok(())
}

/// Every SQL statement this test's application runs from here on.
fn record_queries() -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    db::listen(move |query| sink.lock().unwrap().push(query.sql.to_string()));
    seen
}

fn ran(seen: &Mutex<Vec<String>>, needle: &str) -> bool {
    seen.lock().unwrap().iter().any(|sql| sql.contains(needle))
}

#[laravel::test]
async fn partial_reloads_skip_the_other_props(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;

    let page = app
        .get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia();

    // The live stream reloads only `monitor`; the incident pager only `incidents`. The others'
    // queries must not even run: Inertia would drop an eager prop from the response all the same.
    let seen = record_queries();
    page.reload_only(&["monitor"])
        .await
        .has("monitor.latest_check")
        .missing("chart")
        .missing("uptime")
        .missing("incidents");
    assert!(!ran(&seen, "date_bin"), "the chart query ran");
    assert!(!ran(&seen, "week_ok"), "the uptime query ran");
    assert!(!ran(&seen, "\"incidents\""), "the incident query ran");

    seen.lock().unwrap().clear();
    page.reload_only(&["incidents"])
        .await
        .has("incidents.data")
        .missing("chart")
        .missing("uptime");
    assert!(ran(&seen, "\"incidents\""), "the listener sees the incident query");
    assert!(!ran(&seen, "date_bin") && !ran(&seen, "week_ok"));

    Ok(())
}

#[laravel::test]
async fn another_user_sees_nothing_of_the_monitor(app: Application) -> laravel::Result<()> {
    let monitor = Monitor::factory().create().await?;
    let stranger = User::factory().create().await?;
    create!(Incident::factory() { monitor: &monitor, cause: "secret-cause" }).await?;

    let response = app
        .get(format!("/monitors/{}?page=1", monitor.id))
        .acting_as(&stranger)
        .await;

    response.assert_not_found();
    response.assert_dont_see("secret-cause");

    Ok(())
}
