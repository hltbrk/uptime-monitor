use laravel::http::client;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use app::console::dispatch_due_checks;
use app::jobs::RunCheck;
use app::models::{Check, Monitor, MonitorFactory};

fn at(time: &str) -> Timestamp {
    time.parse().expect("a valid timestamp")
}

fn due_at(time: &str) -> MonitorFactory {
    let due = at(time);
    Monitor::factory().state(move |monitor, _| monitor.next_check_at(due))
}

#[laravel::test]
async fn only_active_monitors_that_are_due_get_queued(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-21T12:00:00.05Z"));
    let queue = queue::fake();
    let due = due_at("2026-12-21T12:00:00Z").create().await?;
    let overdue = due_at("2026-12-21T11:55:00Z").create().await?;
    let next_tick = due_at("2026-12-21T12:00:30Z").every(30).create().await?;
    let paused = due_at("2026-12-21T12:00:00Z").paused().create().await?;

    dispatch_due_checks().await?;

    queue.assert_pushed_times::<RunCheck>(2);
    queue.assert_pushed_where::<RunCheck>(|job| job.monitor.id == due.id && job.tick == at("2026-12-21T12:00:00Z"));
    queue.assert_pushed_where::<RunCheck>(|job| job.monitor.id == overdue.id);

    app.travel_to(at("2026-12-21T12:00:30.05Z"));
    dispatch_due_checks().await?;

    // The two from the first tick are still waiting on the queue, so their unique locks skip them...
    queue.assert_pushed_times::<RunCheck>(3);
    queue.assert_pushed_where::<RunCheck>(|job| {
        job.monitor.id == next_tick.id && job.tick == at("2026-12-21T12:00:30Z")
    });
    queue.assert_not_pushed_where::<RunCheck>(|job| job.monitor.id == paused.id);

    Ok(())
}

#[laravel::test]
async fn a_tick_that_fires_a_moment_early_still_serves_its_monitors(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-21T12:00:29.98Z"));
    let queue = queue::fake();
    let monitor = due_at("2026-12-21T12:00:30Z").create().await?;

    dispatch_due_checks().await?;

    queue.assert_pushed_where::<RunCheck>(|job| job.monitor.id == monitor.id && job.tick == at("2026-12-21T12:00:30Z"));

    Ok(())
}

#[laravel::test]
async fn nothing_is_queued_when_no_monitor_is_due(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-21T12:00:00.05Z"));
    let queue = queue::fake();
    due_at("2026-12-21T12:00:30Z").create().await?;

    dispatch_due_checks().await?;

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn each_monitor_is_checked_on_every_tick_its_interval_names(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-21T11:59:50Z"));
    let _http = client::fake().with("example.test/*", 200).prevent_stray_requests();
    let every_30 = due_at("2026-12-21T12:00:00Z")
        .every(30)
        .state(|monitor, _| monitor.url("https://example.test/30"))
        .create()
        .await?;
    let every_60 = due_at("2026-12-21T12:00:00Z")
        .every(60)
        .state(|monitor, _| monitor.url("https://example.test/60"))
        .create()
        .await?;

    // Tests run queued jobs on the sync connection, so each tick runs its checks right away...
    for tick in ["12:00:00", "12:00:30", "12:01:00", "12:01:30", "12:02:00"] {
        app.travel_to(at(&format!("2026-12-21T{tick}.05Z")));
        dispatch_due_checks().await?;
    }

    let ticks_of = async |monitor: &Monitor| -> laravel::Result<Vec<String>> {
        let checked: Vec<Timestamp> = Check::query()
            .filter(Check::monitor_id.eq(monitor.id))
            .order_by(Check::checked_at)
            .pluck(Check::checked_at)
            .await?;
        Ok(checked
            .iter()
            .map(|time| time.strftime("%H:%M:%S").to_string())
            .collect())
    };
    assert_eq!(
        ticks_of(&every_30).await?,
        ["12:00:00", "12:00:30", "12:01:00", "12:01:30", "12:02:00"]
    );
    assert_eq!(
        ticks_of(&every_60).await?,
        ["12:00:00", "12:01:00", "12:02:00"],
        "never 90 s apart"
    );

    Ok(())
}
