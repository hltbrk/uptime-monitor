use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{Check, HttpMethod, Incident, Monitor, MonitorStatus, User};

#[laravel::test]
async fn a_new_monitor_gets_the_database_defaults(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let monitor = create!(Monitor::factory() {
        user: &user,
        name: "Docs",
        url: "https://laravel.com",
    })
    .await?;

    assert_eq!(monitor.user_id, user.id);
    assert_eq!(monitor.method, HttpMethod::Get);
    assert_eq!(monitor.interval_seconds, 60);
    assert_eq!(monitor.timeout_ms, 5000);
    assert_eq!(monitor.expected_status, 200);
    assert!(monitor.is_active);
    assert_eq!(monitor.status, MonitorStatus::Pending);
    assert!(monitor.last_checked_at.is_none());

    app.assert_model_exists(&monitor).await;
    app.assert_database_has(
        "monitors",
        json!({ "id": monitor.id, "method": "GET", "status": "pending" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn next_check_at_follows_the_application_clock(app: Application) -> laravel::Result<()> {
    app.travel(3.days());
    app.freeze_second();

    let monitor = Monitor::factory().create().await?;
    let stored = monitor.fresh().await?.expect("monitor exists");

    assert_eq!(stored.next_check_at, laravel::now().timestamp());

    Ok(())
}

#[laravel::test]
async fn relationships_load_from_user_to_checks_and_incidents(_app: Application) -> laravel::Result<()> {
    let user = User::factory()
        .has(
            User::monitors,
            Monitor::factory()
                .count(2)
                .has(Monitor::checks, Check::factory().count(3))
                .has(Monitor::incidents, Incident::factory().resolved().count(1)),
        )
        .create()
        .await?;

    assert_eq!(user.monitors().count().await?, 2);

    let monitor = Monitor::query()
        .with((Monitor::user, Monitor::checks, Monitor::incidents))
        .filter(Monitor::user_id.eq(user.id))
        .first()
        .await?
        .expect("monitor exists");

    assert_eq!(monitor.user.id, user.id);
    assert_eq!(monitor.checks.len(), 3);
    assert_eq!(monitor.incidents.len(), 1);
    assert!(monitor.incidents[0].resolved_at.is_some());

    Ok(())
}

#[laravel::test]
async fn the_database_rejects_an_interval_off_the_tick(_app: Application) -> laravel::Result<()> {
    let error = create!(Monitor::factory() { interval_seconds: 45 })
        .await
        .expect_err("45 s is not a multiple of the 30 s tick");
    assert!(
        error.to_string().contains("monitors_interval_seconds_check"),
        "unexpected error: {error}"
    );

    for seconds in Monitor::INTERVALS {
        Monitor::factory().every(seconds).create().await?;
    }

    Ok(())
}

#[laravel::test]
async fn the_interval_constraint_matches_monitor_intervals(_app: Application) -> laravel::Result<()> {
    let name = "monitors_interval_seconds_check";
    let definition = db::query!("SELECT pg_get_constraintdef(oid) FROM pg_constraint WHERE conname = {name}")
        .scalar::<String>()
        .await?
        .expect("the interval check constraint exists");

    // e.g. "CHECK ((interval_seconds = ANY (ARRAY[30, 60, 120, 300, 600])))"
    let list = definition
        .split_once("ARRAY[")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(list, _)| list)
        .unwrap_or_else(|| panic!("unexpected constraint definition: {definition}"));
    let mut in_database: Vec<i32> = list.split(',').map(|value| value.trim().parse().unwrap()).collect();
    in_database.sort_unstable();

    let mut in_code = Monitor::INTERVALS.to_vec();
    in_code.sort_unstable();

    assert_eq!(
        in_database, in_code,
        "migration CHECK and Monitor::INTERVALS drifted apart"
    );

    Ok(())
}

#[laravel::test]
async fn failed_checks_record_why(_app: Application) -> laravel::Result<()> {
    let failed = Check::factory().failed().create().await?;
    let timed_out = Check::factory().timed_out().create().await?;

    assert!(!failed.ok);
    assert_eq!(failed.status_code, Some(500));
    assert!(!timed_out.ok);
    assert_eq!(timed_out.status_code, None);
    assert_eq!(timed_out.error.as_deref(), Some("timeout"));

    Ok(())
}

#[laravel::test]
async fn deleting_a_user_deletes_their_monitors_and_history(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory()
        .for_(Monitor::user, &user)
        .has(Monitor::checks, Check::factory().count(2))
        .has(Monitor::incidents, Incident::factory().count(1))
        .create()
        .await?;

    user.delete().await?;

    app.assert_model_missing(&monitor).await;
    app.assert_database_empty("checks").await;
    app.assert_database_empty("incidents").await;

    Ok(())
}

#[laravel::test]
async fn the_database_rejects_an_email_that_differs_only_in_case(_app: Application) -> laravel::Result<()> {
    // `create!` skips the form's lowercase transform, like a seeder or console command would.
    create!(User::factory() { email: "ada@example.com" }).await?;

    let error = create!(User::factory() { email: "Ada@Example.com" })
        .await
        .expect_err("emails are unique regardless of case");
    assert!(
        error.to_string().contains("users_email_lower_unique"),
        "unexpected error: {error}"
    );

    Ok(())
}
