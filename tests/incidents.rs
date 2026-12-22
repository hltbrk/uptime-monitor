use laravel::http::client;
use laravel::mail::Email;
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;
use laravel::time::{SignedDuration, Timestamp};

use app::jobs::RunCheck;
use app::jobs::run_check::record;
use app::mail::downtime;
use app::models::{Incident, IncidentResolution, Monitor, MonitorStatus, User};
use app::notifications::{MonitorDown, MonitorRecovered};
use app::services::check_runner::CheckResult;

const UP: CheckResult = CheckResult::Up {
    status_code: 200,
    response_ms: 120,
};
const DOWN: CheckResult = CheckResult::UnexpectedStatus {
    status_code: 500,
    response_ms: 80,
    expected: 200,
};

fn at(time: &str) -> Timestamp {
    time.parse().expect("a valid timestamp")
}

/// A 30 s monitor owned by `user`, in `status`, due at the frozen clock's tick. The form fields match
/// `form()` below, so an edit test changes exactly one setting.
async fn monitor(app: &Application, user: &User, status: MonitorStatus) -> laravel::Result<Monitor> {
    app.travel_to(at("2026-12-22T12:00:00Z"));
    Monitor::factory()
        .for_(Monitor::user, user)
        .every(30)
        .state(move |monitor, _| {
            monitor
                .name("Docs")
                .url("https://example.test/health")
                .timeout_ms(2000)
                .expected_status(200)
                .status(status)
                .next_check_at(at("2026-12-22T12:00:00Z"))
        })
        .create()
        .await
}

/// Record `result` for the monitor's current tick, then move the clock to the next tick.
async fn check(app: &Application, monitor: &Monitor, result: CheckResult) -> laravel::Result<Monitor> {
    let planned = monitor.fresh().await?.expect("monitor exists");
    let tick = Monitor::current_tick(laravel::now().timestamp());
    assert!(record(&planned, tick, &result).await?.is_some(), "result stored");
    app.travel(30.seconds());

    Ok(monitor.fresh().await?.expect("monitor exists"))
}

async fn incidents(monitor: &Monitor) -> laravel::Result<Vec<Incident>> {
    Incident::query()
        .filter(Incident::monitor_id.eq(monitor.id))
        .order_by(Incident::started_at)
        .get()
        .await
}

/// Each time appears in both bodies, and every appearance says it is UTC.
fn shows_times_in_utc(mail: &Email, times: &[&str]) -> bool {
    [mail.html(), mail.text()].into_iter().all(|body| {
        let body = body.unwrap_or_default();
        times.iter().all(|time| {
            let labelled = format!("{time} UTC");
            body.contains(&labelled) && body.matches(time).count() == body.matches(&labelled).count()
        })
    })
}

fn form<'a>(overrides: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields = vec![
        ("name", "Docs"),
        ("url", "https://example.test/health"),
        ("method", "GET"),
        ("interval_seconds", "30"),
        ("timeout_ms", "2000"),
        ("expected_status", "200"),
        ("is_active", "on"),
    ];
    for (key, value) in overrides {
        if let Some(field) = fields.iter_mut().find(|(field, _)| field == key) {
            field.1 = value;
        }
    }
    fields.retain(|(_, value)| *value != "<omit>");
    fields
}

#[laravel::test]
async fn a_failing_http_check_opens_an_incident_and_queues_one_alert(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.test/*", 500).prevent_stray_requests();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;

    RunCheck {
        monitor: monitor.clone(),
        tick: at("2026-12-22T12:00:00Z"),
    }
    .dispatch_sync()
    .await?;

    let [incident] = incidents(&monitor).await?.try_into().expect("one incident");
    assert_eq!(incident.started_at, at("2026-12-22T12:00:00Z"));
    assert_eq!(incident.resolved_at, None);
    assert_eq!(incident.cause, "HTTP 500 (expected 200)");
    notifications.assert_sent_times::<MonitorDown>(1);
    notifications.assert_sent_to_where::<MonitorDown>(&user, |sent| {
        sent.queued()
            && sent.notification().incident.id == incident.id
            && sent.mail().is_some_and(|mail| {
                let text = mail.text().unwrap_or_default();
                mail.subject() == "Docs erişilemiyor"
                    && text.contains("HTTP 500 (expected 200)")
                    && shows_times_in_utc(mail, &["2026-12-22 12:00:00"])
                    && text.contains(&format!("/monitors/{}", monitor.id))
            })
    });

    Ok(())
}

#[laravel::test]
async fn staying_down_keeps_one_incident_and_one_alert(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;

    for _ in 0..3 {
        check(&app, &monitor, DOWN).await?;
    }

    let [incident] = incidents(&monitor).await?.try_into().expect("still one incident");
    assert_eq!(
        incident.started_at,
        at("2026-12-22T12:00:00Z"),
        "the first failure starts it"
    );
    assert_eq!(incident.resolved_at, None);
    notifications.assert_sent_times::<MonitorDown>(1);
    notifications.assert_not_sent::<MonitorRecovered>();

    Ok(())
}

#[laravel::test]
async fn coming_back_up_closes_the_incident_and_says_so_once(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;

    check(&app, &monitor, DOWN).await?; // 12:00:00
    check(&app, &monitor, DOWN).await?; // 12:00:30
    let recovered = check(&app, &monitor, UP).await?; // 12:01:00
    check(&app, &monitor, UP).await?; // 12:01:30

    assert_eq!(recovered.status, MonitorStatus::Up);
    let [incident] = incidents(&monitor).await?.try_into().expect("one incident");
    assert_eq!(incident.started_at, at("2026-12-22T12:00:00Z"));
    assert_eq!(incident.resolved_at, Some(at("2026-12-22T12:01:00Z")));
    assert_eq!(incident.resolution, Some(IncidentResolution::Recovered));
    notifications.assert_sent_times::<MonitorDown>(1);
    notifications.assert_sent_times::<MonitorRecovered>(1);
    notifications.assert_sent_to_where::<MonitorRecovered>(&user, |sent| {
        sent.queued()
            && sent.mail().is_some_and(|mail| {
                let text = mail.text().unwrap_or_default();
                mail.subject() == "Docs yeniden erişilebilir"
                    && text.contains("1 dk 0 sn")
                    && shows_times_in_utc(mail, &["2026-12-22 12:00:00", "2026-12-22 12:01:00"])
            })
    });

    Ok(())
}

#[laravel::test]
async fn each_outage_gets_its_own_incident(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;

    for result in [DOWN, UP, DOWN] {
        check(&app, &monitor, result).await?;
    }

    let incidents = incidents(&monitor).await?;
    assert_eq!(incidents.len(), 2);
    assert_eq!(incidents[0].resolved_at, Some(at("2026-12-22T12:00:30Z")));
    assert_eq!(incidents[1].started_at, at("2026-12-22T12:01:00Z"));
    assert_eq!(incidents[1].resolved_at, None);
    notifications.assert_sent_times::<MonitorDown>(2);
    notifications.assert_sent_times::<MonitorRecovered>(1);

    Ok(())
}

#[laravel::test]
async fn a_first_answer_of_up_is_not_a_recovery(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let fine = monitor(&app, &user, MonitorStatus::Pending).await?;
    let broken = monitor(&app, &user, MonitorStatus::Pending).await?;

    check(&app, &fine, UP).await?;
    app.travel_to(at("2026-12-22T12:00:00Z"));
    check(&app, &broken, DOWN).await?;

    assert!(incidents(&fine).await?.is_empty());
    assert_eq!(incidents(&broken).await?.len(), 1, "pending -> down is an outage");
    notifications.assert_not_sent::<MonitorRecovered>();
    notifications.assert_sent_times::<MonitorDown>(1);

    Ok(())
}

#[laravel::test]
async fn changing_what_is_measured_closes_the_incident_without_a_word(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;
    check(&app, &monitor, DOWN).await?;
    let edited_at = laravel::now().timestamp();

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(form(&[("timeout_ms", "10000")]))
        .await
        .assert_redirect();

    let [closed] = incidents(&monitor).await?.try_into().expect("one incident");
    assert_eq!(closed.resolved_at, Some(edited_at));
    assert_eq!(closed.resolution, Some(IncidentResolution::SettingsChanged));
    let edited = monitor.fresh().await?.expect("monitor exists");
    assert_eq!(edited.status, MonitorStatus::Pending);
    notifications.assert_not_sent::<MonitorRecovered>();

    // Measured the new way, the site is still down: that is a new outage, and news.
    check(&app, &monitor, DOWN).await?;
    let incidents = incidents(&monitor).await?;
    assert_eq!(incidents.len(), 2);
    assert_eq!(incidents[1].resolved_at, None);
    notifications.assert_sent_times::<MonitorDown>(2);

    Ok(())
}

#[laravel::test]
async fn pausing_closes_the_incident_without_a_word(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;
    check(&app, &monitor, DOWN).await?;
    let paused_at = laravel::now().timestamp();
    let path = format!("/monitors/{}", monitor.id);

    app.put(&path)
        .acting_as(&user)
        .form(form(&[("is_active", "<omit>")]))
        .await
        .assert_redirect();

    let [closed] = incidents(&monitor).await?.try_into().expect("one incident");
    assert_eq!(closed.resolved_at, Some(paused_at));
    assert_eq!(closed.resolution, Some(IncidentResolution::Paused));
    let paused = monitor.fresh().await?.expect("monitor exists");
    assert!(!paused.is_active);
    assert_eq!(paused.status, MonitorStatus::Pending, "nobody measured it since");

    app.travel(10.minutes());
    app.put(&path).acting_as(&user).form(form(&[])).await.assert_redirect();
    check(&app, &monitor, UP).await?;

    assert_eq!(incidents(&monitor).await?.len(), 1, "up after a pause opens nothing");
    notifications.assert_sent_times::<MonitorDown>(1);
    notifications.assert_not_sent::<MonitorRecovered>();

    Ok(())
}

#[laravel::test]
async fn a_check_that_finishes_after_a_pause_is_discarded(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;
    let in_flight = monitor.clone();

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(form(&[("is_active", "<omit>")]))
        .await
        .assert_redirect();
    let stored = record(&in_flight, at("2026-12-22T12:00:00Z"), &DOWN).await?;

    assert!(stored.is_none());
    assert!(incidents(&monitor).await?.is_empty());
    notifications.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_already_open_incident_is_not_opened_twice(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;
    // Written by something other than `record` (a seeder, raw SQL): the monitor says up, yet an
    // incident is open. Going down must not trip the one-open-incident index.
    create!(Incident {
        monitor: &monitor,
        started_at: at("2026-12-22T11:00:00Z"),
        cause: "earlier",
    })
    .await?;

    check(&app, &monitor, DOWN).await?;

    let [incident] = incidents(&monitor).await?.try_into().expect("still one incident");
    assert_eq!(incident.cause, "earlier");
    notifications.assert_not_sent::<MonitorDown>();

    Ok(())
}

#[laravel::test]
async fn a_long_connection_error_is_kept_whole_as_the_cause(app: Application) -> laravel::Result<()> {
    let _notifications = notification::fake();
    let user = User::factory().create().await?;
    let monitor = monitor(&app, &user, MonitorStatus::Up).await?;
    let error = format!("the HTTP request to https://example.test/{} failed", "a".repeat(2000));

    check(&app, &monitor, CheckResult::ConnectionFailed(error.clone())).await?;

    let [incident] = incidents(&monitor).await?.try_into().expect("one incident");
    assert_eq!(incident.cause, error);

    Ok(())
}

#[laravel::test]
async fn the_database_keeps_incidents_consistent(app: Application) -> laravel::Result<()> {
    let monitor = Monitor::factory().create().await?;
    let started_at = at("2026-12-22T12:00:00Z");
    app.travel_to(at("2026-12-22T12:05:00Z"));

    create!(Incident::factory() { monitor: &monitor, started_at: started_at }).await?;
    let second_open = create!(Incident::factory() { monitor: &monitor, started_at: started_at }).await;
    let error = second_open.expect_err("one open incident per monitor");
    assert!(error.to_string().contains("incidents_one_open_per_monitor"), "{error}");

    for _ in 0..2 {
        create!(Incident::factory().resolved() { monitor: &monitor, started_at: started_at }).await?;
    }
    let other = Monitor::factory().create().await?;
    create!(Incident::factory() { monitor: &other }).await?;

    let without_resolution = create!(Incident::factory() {
        monitor: &monitor,
        started_at: started_at,
        resolved_at: laravel::now(),
    })
    .await
    .expect_err("closed without saying why");
    assert!(
        without_resolution
            .to_string()
            .contains("incidents_resolution_matches_resolved_at_check"),
        "{without_resolution}"
    );

    let resolved_too_early = create!(Incident::factory().resolved() {
        monitor: &monitor,
        started_at: at("2026-12-22T13:00:00Z"),
    })
    .await
    .expect_err("resolved before it started");
    assert!(
        resolved_too_early
            .to_string()
            .contains("incidents_resolved_after_started_check"),
        "{resolved_too_early}"
    );

    Ok(())
}

#[laravel::test]
async fn downtime_reads_in_hours_minutes_and_seconds(_app: Application) -> laravel::Result<()> {
    assert_eq!(downtime(SignedDuration::from_secs(45)), "45 sn");
    assert_eq!(downtime(SignedDuration::from_secs(60)), "1 dk 0 sn");
    assert_eq!(downtime(SignedDuration::from_secs(3_920)), "1 sa 5 dk 20 sn");

    Ok(())
}
