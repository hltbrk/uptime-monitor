use std::net::TcpListener;

use laravel::http::Method;
use laravel::http::client;
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use app::jobs::RunCheck;
use app::jobs::run_check::record;
use app::models::{Check, HttpMethod, Monitor, MonitorFactory, MonitorStatus};
use app::services::check_runner::CheckResult;

const URL: &str = "https://example.test/health";

fn monitor() -> MonitorFactory {
    Monitor::factory().state(|monitor, _| monitor.url(URL))
}

fn at(time: &str) -> Timestamp {
    time.parse().expect("a valid timestamp")
}

fn current_tick() -> Timestamp {
    Monitor::current_tick(laravel::now().timestamp())
}

async fn run(monitor: Monitor) -> laravel::Result<(Monitor, Check)> {
    let id = monitor.id;
    RunCheck {
        monitor,
        tick: current_tick(),
    }
    .dispatch_sync()
    .await?;

    let check = Check::query().first().await?.expect("a check was stored");
    Ok((Monitor::find_or_fail(id).await?, check))
}

#[laravel::test]
async fn the_expected_status_marks_the_monitor_up(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let http = client::fake().with("example.test/*", 200).prevent_stray_requests();

    let (monitor, check) = run(monitor().create().await?).await?;

    http.assert_sent(|request| request.method() == Method::GET && request.url() == URL);
    assert_eq!(monitor.status, MonitorStatus::Up);
    assert_eq!(monitor.last_checked_at, Some(laravel::now().timestamp()));
    assert_eq!(check.monitor_id, monitor.id);
    assert!(check.ok);
    assert_eq!(check.status_code, Some(200));
    assert!(check.response_ms.is_some_and(|ms| ms >= 0));
    assert_eq!(check.error, None);
    assert_eq!(check.checked_at, laravel::now().timestamp());

    Ok(())
}

#[laravel::test]
async fn an_unexpected_status_marks_the_monitor_down(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.test/*", 500).prevent_stray_requests();

    let (monitor, check) = run(monitor().create().await?).await?;

    assert_eq!(monitor.status, MonitorStatus::Down);
    assert!(!check.ok);
    assert_eq!(check.status_code, Some(500));
    assert!(check.response_ms.is_some(), "a response arrived, so it was timed");
    assert_eq!(check.error.as_deref(), Some("HTTP 500 (expected 200)"));

    Ok(())
}

#[laravel::test]
async fn head_monitors_send_head_and_compare_their_own_expected_status(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("example.test/*", 204).prevent_stray_requests();
    let monitor = monitor()
        .state(|monitor, _| monitor.method(HttpMethod::Head).expected_status(204))
        .create()
        .await?;

    let (monitor, check) = run(monitor).await?;

    http.assert_sent(|request| request.method() == Method::HEAD);
    assert_eq!(monitor.status, MonitorStatus::Up);
    assert_eq!(check.status_code, Some(204));

    Ok(())
}

#[laravel::test]
async fn a_failed_connection_marks_the_monitor_down_with_the_reason(_app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("example.test/*", client::failed_connection())
        .prevent_stray_requests();

    let (monitor, check) = run(monitor().create().await?).await?;

    assert_eq!(monitor.status, MonitorStatus::Down);
    assert!(!check.ok);
    assert_eq!(check.status_code, None);
    assert_eq!(check.response_ms, None);
    let error = check.error.expect("the reason is stored");
    assert!(error.contains("connection failed"), "{error}");

    Ok(())
}

/// Checks may reach this machine, as in local development: the timeout test needs a local socket.
fn app_allowing_private_targets() -> Application {
    app::testing::configure()
        .with_env("MONITOR_ALLOW_PRIVATE_TARGETS", "true")
        .create()
}

#[laravel::test(app = app_allowing_private_targets)]
async fn a_server_slower_than_the_timeout_marks_the_monitor_down(_app: Application) -> laravel::Result<()> {
    // client::fake() can't fake a timeout, so a local socket accepts the connection and never answers...
    let silent = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/", silent.local_addr()?);
    let _http = client::fake()
        .allow_stray_requests([format!("{url}*")])
        .prevent_stray_requests();
    let monitor = Monitor::factory()
        .state(move |monitor, _| monitor.url(url.clone()).timeout_ms(100))
        .create()
        .await?;

    let (monitor, check) = run(monitor).await?;

    assert_eq!(monitor.status, MonitorStatus::Down);
    assert_eq!(check.status_code, None);
    assert_eq!(check.response_ms, None);
    assert_eq!(check.error.as_deref(), Some("timeout"));

    Ok(())
}

/// A monitor due at the tick `due`, checked by the tick at `tick`, with the clock frozen at `now`.
async fn schedule_case(app: &Application, interval: i32, due: &str, tick: &str, now: &str) -> laravel::Result<Monitor> {
    app.travel_to(at(now));
    let _http = client::fake().with("example.test/*", 200).prevent_stray_requests();
    let due = at(due);
    let monitor = monitor()
        .every(interval)
        .state(move |monitor, _| monitor.next_check_at(due))
        .create()
        .await?;

    RunCheck {
        monitor: monitor.clone(),
        tick: at(tick),
    }
    .dispatch_sync()
    .await?;

    Ok(monitor.fresh().await?.expect("monitor exists"))
}

#[laravel::test]
async fn next_check_at_advances_from_the_planned_tick(app: Application) -> laravel::Result<()> {
    let monitor = schedule_case(
        &app,
        30,
        "2026-12-21T12:00:00Z",
        "2026-12-21T12:00:00Z",
        "2026-12-21T12:00:02Z",
    )
    .await?;

    assert_eq!(
        monitor.next_check_at,
        at("2026-12-21T12:00:30Z"),
        "the worker's 2 s delay doesn't shift it"
    );

    Ok(())
}

#[laravel::test]
async fn a_slow_check_keeps_the_schedule(app: Application) -> laravel::Result<()> {
    let monitor = schedule_case(
        &app,
        30,
        "2026-12-21T12:00:00Z",
        "2026-12-21T12:00:00Z",
        "2026-12-21T12:00:26Z",
    )
    .await?;

    assert_eq!(
        monitor.next_check_at,
        at("2026-12-21T12:00:30Z"),
        "a 26 s check is still followed by the next tick"
    );

    Ok(())
}

#[laravel::test]
async fn the_next_due_time_lands_on_the_tick_it_names(app: Application) -> laravel::Result<()> {
    // The bug a real run showed: a due time just after a tick waited one extra tick (90 s for 60 s)...
    let monitor = schedule_case(
        &app,
        60,
        "2026-12-21T12:00:01.84Z",
        "2026-12-21T12:00:30Z",
        "2026-12-21T12:00:31.9Z",
    )
    .await?;

    assert_eq!(monitor.next_check_at, at("2026-12-21T12:01:00Z"));
    assert!(!monitor.is_due(at("2026-12-21T12:00:30Z")));
    assert!(
        monitor.is_due(at("2026-12-21T12:01:00Z")),
        "the 12:01:00 tick checks it"
    );

    Ok(())
}

#[laravel::test]
async fn after_a_long_outage_the_schedule_restarts_from_the_current_tick(app: Application) -> laravel::Result<()> {
    let monitor = schedule_case(
        &app,
        60,
        "2026-12-21T09:00:00Z",
        "2026-12-21T12:00:00Z",
        "2026-12-21T12:00:02Z",
    )
    .await?;

    assert_eq!(
        monitor.next_check_at,
        at("2026-12-21T12:01:00Z"),
        "missed checks aren't backfilled"
    );
    assert_eq!(Check::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_check_delayed_past_its_tick_is_caught_up_at_the_next_one(app: Application) -> laravel::Result<()> {
    // Queued by the 12:00:00 tick, but a busy worker only ran it at 12:00:40...
    let monitor = schedule_case(
        &app,
        30,
        "2026-12-21T12:00:00Z",
        "2026-12-21T12:00:00Z",
        "2026-12-21T12:00:40Z",
    )
    .await?;

    assert_eq!(monitor.next_check_at, at("2026-12-21T12:00:30Z"));
    assert!(monitor.is_due(at("2026-12-21T12:01:00Z")));

    Ok(())
}

#[laravel::test]
async fn a_resumed_monitor_is_checked_at_once_then_follows_its_interval(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-21T12:00:02Z"));
    let http = client::fake().with("example.test/*", 200).prevent_stray_requests();
    let mut monitor = monitor().every(30).paused().create().await?;

    app.travel_to(at("2026-12-23T08:00:00.4Z"));
    update!(monitor { is_active: true }).await?;
    let (monitor, _) = run(monitor).await?;

    http.assert_sent_count(1);
    assert_eq!(monitor.next_check_at, at("2026-12-23T08:00:30Z"));

    Ok(())
}

#[laravel::test]
async fn paused_or_not_yet_due_monitors_are_not_checked(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-21T12:00:00.2Z"));
    let http = client::fake().prevent_stray_requests();
    let paused = monitor().paused().create().await?;
    let next_tick = monitor()
        .state(|monitor, _| monitor.next_check_at(at("2026-12-21T12:00:30Z")))
        .create()
        .await?;

    let tick = current_tick();
    RunCheck { monitor: paused, tick }.dispatch_sync().await?;
    RunCheck {
        monitor: next_tick,
        tick,
    }
    .dispatch_sync()
    .await?;

    http.assert_nothing_sent();
    assert_eq!(Check::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_late_duplicate_from_an_earlier_tick_is_skipped(app: Application) -> laravel::Result<()> {
    // Another run already served the 12:00:00 tick and moved the monitor to 12:00:30; this copy
    // of the 12:00:00 job only reaches a worker at 12:00:31, inside the next tick's window...
    app.travel_to(at("2026-12-21T12:00:31Z"));
    let http = client::fake().prevent_stray_requests();
    let monitor = monitor()
        .every(30)
        .state(|monitor, _| monitor.next_check_at(at("2026-12-21T12:00:30Z")))
        .create()
        .await?;

    RunCheck {
        monitor,
        tick: at("2026-12-21T12:00:00Z"),
    }
    .dispatch_sync()
    .await?;

    http.assert_nothing_sent();
    assert_eq!(
        Check::query().count().await?,
        0,
        "the 12:00:30 tick checks it, not this copy"
    );

    Ok(())
}

#[laravel::test]
async fn a_tick_serves_the_due_times_in_its_window(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        Monitor::current_tick(at("2026-12-21T12:00:00.3Z")),
        at("2026-12-21T12:00:00Z")
    );
    assert_eq!(
        Monitor::current_tick(at("2026-12-21T11:59:59.98Z")),
        at("2026-12-21T12:00:00Z"),
        "a tick that fires a moment early"
    );
    assert_eq!(
        Monitor::current_tick(at("2026-12-21T12:00:29.9Z")),
        at("2026-12-21T12:00:30Z")
    );
    assert_eq!(
        Monitor::due_before(at("2026-12-21T12:00:00Z")),
        at("2026-12-21T12:00:30Z")
    );
    assert_eq!(
        Monitor::tick_start(at("2026-12-21T12:00:29.9Z")),
        at("2026-12-21T12:00:00Z")
    );

    Ok(())
}

#[laravel::test]
async fn a_result_measured_with_old_settings_is_discarded(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let planned = monitor().create().await?;
    let mut edited = Monitor::find_or_fail(planned.id).await?;
    update!(edited { timeout_ms: 10_000 }).await?;

    let result = CheckResult::Up {
        status_code: 200,
        response_ms: 120,
    };
    let stored = record(&planned, current_tick(), &result).await?;

    assert!(stored.is_none());
    assert_eq!(Check::query().count().await?, 0);
    let monitor = Monitor::find_or_fail(planned.id).await?;
    assert_eq!(monitor.status, MonitorStatus::Pending);
    assert_eq!(monitor.last_checked_at, None::<Timestamp>);

    Ok(())
}

#[laravel::test]
async fn a_result_for_a_rescheduled_or_deleted_monitor_is_discarded(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let result = CheckResult::Timeout;

    let planned = monitor().create().await?;
    let mut rescheduled = Monitor::find_or_fail(planned.id).await?;
    update!(rescheduled {
        next_check_at: laravel::now().timestamp() + 1.minutes()
    })
    .await?;
    assert!(
        record(&planned, current_tick(), &result).await?.is_none(),
        "another run already moved the schedule"
    );

    let gone = monitor().create().await?;
    Monitor::find_or_fail(gone.id).await?.delete().await?;
    assert!(
        record(&gone, current_tick(), &result).await?.is_none(),
        "the monitor was deleted mid-check"
    );

    assert_eq!(Check::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_unchanged_monitor_stores_the_result(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let planned = monitor().create().await?;
    let mut renamed = Monitor::find_or_fail(planned.id).await?;
    update!(renamed { name: "Renamed" }).await?;

    assert!(
        record(&planned, current_tick(), &CheckResult::Timeout).await?.is_some(),
        "a new name doesn't change the measurement"
    );
    assert_eq!(Monitor::find_or_fail(planned.id).await?.status, MonitorStatus::Down);

    Ok(())
}

#[laravel::test]
async fn consecutive_ticks_each_produce_a_check(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let _http = client::fake().with("example.test/*", 200).prevent_stray_requests();
    let monitor = monitor().every(30).create().await?;
    let first_tick = laravel::now().timestamp();

    // dispatch(), not dispatch_sync(): only a real dispatch takes the unique lock...
    RunCheck {
        monitor: monitor.clone(),
        tick: current_tick(),
    }
    .dispatch()
    .await?;
    app.travel(30.seconds());
    RunCheck {
        monitor: monitor.fresh().await?.expect("monitor exists"),
        tick: current_tick(),
    }
    .dispatch()
    .await?;

    let checked_at: Vec<Timestamp> = Check::query()
        .order_by(Check::checked_at)
        .pluck(Check::checked_at)
        .await?;
    assert_eq!(
        checked_at,
        [first_tick, first_tick + 30.seconds()],
        "the lock was released when the first run ended"
    );

    Ok(())
}

#[laravel::test]
async fn a_queued_check_blocks_a_duplicate_of_the_same_monitor(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let first = monitor().create().await?;
    let other = monitor().create().await?;

    RunCheck {
        monitor: first.clone(),
        tick: current_tick(),
    }
    .dispatch()
    .await?;
    RunCheck {
        monitor: first.clone(),
        tick: current_tick(),
    }
    .dispatch()
    .await?;
    RunCheck {
        monitor: other.clone(),
        tick: current_tick(),
    }
    .dispatch()
    .await?;

    queue.assert_pushed_times::<RunCheck>(2);
    queue.assert_pushed_where::<RunCheck>(|job| job.monitor.id == first.id);
    queue.assert_pushed_where::<RunCheck>(|job| job.monitor.id == other.id);

    Ok(())
}
