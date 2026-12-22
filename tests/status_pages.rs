use std::sync::{Arc, Mutex};

use laravel::auth::Access;
use laravel::db;
use laravel::model::create;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use app::models::{
    Check, Incident, Monitor, MonitorStatus, PublicState, PublicStatusPage, StatusPage, StatusPagePolicy, User,
};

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

async fn public_page(user: &User, slug: &str, monitors: &[&Monitor]) -> laravel::Result<StatusPage> {
    let page = create!(StatusPage::factory() {
        user: user,
        slug: slug,
        title: "Acme durum",
        is_public: true,
    })
    .await?;
    let ids: Vec<u64> = monitors.iter().map(|monitor| monitor.id).collect();
    page.sync_monitors(&ids).await?;
    Ok(page)
}

/// Every SQL statement this test's application runs from here on.
fn record_queries() -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    db::listen(move |query| sink.lock().unwrap().push(query.sql.to_string()));
    seen
}

// --- The public page ---

#[laravel::test]
async fn a_guest_sees_names_and_states_but_no_internals(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-12-22T12:00:00Z"));
    let user = User::factory().create().await?;
    let api = create!(Monitor::factory() {
        user: &user,
        name: "API",
        url: "https://internal-api.acme.test/health",
        status: MonitorStatus::Down,
    })
    .await?;
    let site = create!(Monitor::factory() { user: &user, name: "Web sitesi", status: MonitorStatus::Up }).await?;
    let paused = create!(Monitor::factory() {
        user: &user,
        name: "Eski panel",
        status: MonitorStatus::Up,
        is_active: false,
    })
    .await?;
    create!(Incident::factory() {
        monitor: &api,
        started_at: at("2026-12-22T11:40:00Z"),
        cause: "connection refused: https://internal-api.acme.test/health",
    })
    .await?;
    Check::factory()
        .for_(Check::monitor, &api)
        .state(|check, _| check.ok(false).error("secret-error-text"))
        .create()
        .await?;
    // Shown in the page's order, not by name or ID.
    public_page(&user, "acme", &[&site, &api, &paused]).await?;

    let response = app.get("/status/acme").await;

    response.assert_ok();
    response.assert_dont_see("internal-api.acme.test");
    response.assert_dont_see("secret-error-text");
    response.assert_dont_see("connection refused");
    // Without `.etc()` a scope fails on any key it didn't check: nothing beyond these is sent.
    response
        .assert_inertia()
        .component("status/Show")
        .scope("page", |page| {
            page.equals("title", "Acme durum")
                .equals("generated_at", "2026-12-22T12:00:00Z")
                .has_count("monitors", 3)
                .scope("monitors.0", |monitor| {
                    monitor
                        .equals("name", "Web sitesi")
                        .equals("state", "up")
                        .equals("outage_since", Value::Null)
                        .has_count("days", PublicStatusPage::DAYS as usize)
                })
                .scope("monitors.1", |monitor| {
                    monitor
                        .equals("name", "API")
                        .equals("state", "down")
                        .equals("outage_since", "2026-12-22T11:40:00Z")
                        .has_count("days", PublicStatusPage::DAYS as usize)
                })
                .scope("monitors.2", |monitor| {
                    monitor
                        .equals("name", "Eski panel")
                        .equals("state", "paused")
                        .equals("outage_since", Value::Null)
                        .has_count("days", PublicStatusPage::DAYS as usize)
                })
        })
        .scope("page.monitors.1.days.89", |day| {
            day.equals("date", "2026-12-22")
                .equals("checks", 1)
                .equals("ok", 0)
                .equals("percent", 0.0)
        });

    Ok(())
}

#[laravel::test]
async fn daily_bars_count_checks_per_utc_day_and_keep_empty_days(app: Application) -> laravel::Result<()> {
    let now = at("2026-12-22T12:00:00Z");
    app.travel_to(now);
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let other = Monitor::factory().for_(Monitor::user, &user).create().await?;

    check(&monitor, "2026-12-22T00:00:00Z", true).await?;
    check(&monitor, "2026-12-22T11:59:59Z", false).await?;
    check(&monitor, "2026-12-21T23:59:59Z", true).await?;
    check(&monitor, "2026-12-21T00:00:01Z", true).await?;
    check(&monitor, "2026-12-21T10:00:00Z", true).await?;
    check(&monitor, "2026-12-21T11:00:00Z", false).await?;
    // The first of the 90 days, and the day before it.
    check(&monitor, "2026-09-24T08:00:00Z", true).await?;
    check(&monitor, "2026-09-23T23:59:59Z", false).await?;
    // Another monitor's checks, and one off the page, count for nothing here.
    check(&other, "2026-12-22T01:00:00Z", false).await?;
    let elsewhere = Monitor::factory().for_(Monitor::user, &user).create().await?;
    check(&elsewhere, "2026-12-22T01:00:00Z", false).await?;
    public_page(&user, "acme", &[&monitor, &other]).await?;

    let page = PublicStatusPage::find("acme", now).await?.expect("the page is public");
    let days = &page.monitors[0].days;
    let day = |date: &str| {
        let date: laravel::time::civil::Date = date.parse().unwrap();
        days.iter().find(|day| day.date == date).expect("the day has a bar")
    };

    assert_eq!(days.len(), 90);
    assert_eq!(days[0].date.to_string(), "2026-09-24");
    assert_eq!(days[89].date.to_string(), "2026-12-22");
    assert!(
        days.windows(2)
            .all(|pair| pair[0].date.tomorrow().unwrap() == pair[1].date)
    );

    assert_eq!((day("2026-12-22").uptime.checks, day("2026-12-22").uptime.ok), (2, 1));
    assert_eq!(day("2026-12-22").uptime.percent, Some(50.0));
    assert_eq!((day("2026-12-21").uptime.checks, day("2026-12-21").uptime.ok), (4, 3));
    assert_eq!(day("2026-12-21").uptime.percent, Some(75.0));
    assert_eq!((day("2026-09-24").uptime.checks, day("2026-09-24").uptime.ok), (1, 1));
    assert_eq!(day("2026-12-20").uptime.checks, 0, "a day without checks stays");
    assert_eq!(day("2026-12-20").uptime.percent, None, "no data is not 0 % or 100 %");

    let other_days = &page.monitors[1].days;
    assert_eq!(other_days.len(), 90);
    assert_eq!(other_days.iter().map(|day| day.uptime.checks).sum::<i64>(), 1);
    assert_eq!(page.monitors[1].state, PublicState::Pending);

    Ok(())
}

#[laravel::test]
async fn private_unknown_and_malformed_slugs_are_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(StatusPage::factory() { user: &user, slug: "draft", title: "secret-draft-title" }).await?;

    let response = app.get("/status/draft").await;
    response.assert_not_found();
    response.assert_dont_see("secret-draft-title");
    app.get("/status/nobody-here").await.assert_not_found();
    for slug in ["Draft", "a--b", "x"] {
        app.get(format!("/status/{slug}")).await.assert_not_found();
    }

    Ok(())
}

// --- Cache and rate limit ---

#[laravel::test]
async fn a_second_visit_within_the_ttl_runs_no_queries(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = create!(Monitor::factory() { user: &user, name: "API" }).await?;
    public_page(&user, "acme", &[&monitor]).await?;

    app.get("/status/acme").await.assert_ok();

    let seen = record_queries();
    app.get("/status/acme")
        .await
        .assert_inertia()
        .equals("page.monitors.0.name", "API");
    assert!(
        seen.lock().unwrap().is_empty(),
        "cached visit ran {:?}",
        seen.lock().unwrap()
    );

    // A rename shows up once the copy expires: after one tick, not before.
    let id = monitor.id;
    db::query!("UPDATE monitors SET name = 'API v2' WHERE id = {id}")
        .update()
        .await?;
    app.travel(29.seconds());
    app.get("/status/acme")
        .await
        .assert_inertia()
        .equals("page.monitors.0.name", "API");
    app.travel(2.seconds());
    app.get("/status/acme")
        .await
        .assert_inertia()
        .equals("page.monitors.0.name", "API v2");

    Ok(())
}

#[laravel::test]
async fn unpublishing_takes_effect_at_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let page = public_page(&user, "acme", &[&monitor]).await?;
    app.get("/status/acme").await.assert_ok();

    app.put(format!("/status-pages/{}", page.id))
        .acting_as(&user)
        .json(json!({ "title": "Acme", "slug": "acme", "is_public": false, "monitor_ids": [monitor.id] }))
        .await
        .assert_redirect();

    app.get("/status/acme").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_public_page_is_rate_limited_per_visitor(app: Application) -> laravel::Result<()> {
    for _ in 0..60 {
        app.get("/status/nobody-here").await.assert_not_found();
    }

    app.get("/status/nobody-here")
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();
    app.get("/status/nobody-here")
        .with_ip([203, 0, 113, 7])
        .await
        .assert_not_found();

    app.travel(2.seconds());
    app.get("/status/nobody-here").await.assert_not_found();

    Ok(())
}

// --- Managing pages ---

#[laravel::test]
async fn the_owner_creates_a_page_with_monitors_in_order(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let first = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let second = Monitor::factory().for_(Monitor::user, &user).create().await?;

    app.post("/status-pages")
        .acting_as(&user)
        .json(json!({ "title": "Durum Sayfası", "is_public": true, "monitor_ids": [second.id, first.id] }))
        .await
        .assert_redirect_to("/status-pages");
    app.post("/status-pages")
        .acting_as(&user)
        .json(json!({ "title": "Durum Sayfası", "monitor_ids": [] }))
        .await
        .assert_redirect_to("/status-pages");

    let pages = StatusPage::query().order_by(StatusPage::id).get().await?;
    assert_eq!(
        pages[0].slug, "durum-sayfasi",
        "made from the title, Turkish letters folded"
    );
    assert!(pages[0].is_public);
    assert_eq!(pages[0].monitor_ids().await?, vec![second.id, first.id]);
    assert_eq!(pages[1].slug, "durum-sayfasi-2");
    assert!(!pages[1].is_public);

    app.get("/status-pages")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("status-pages/Index")
        .has_count("pages", 2)
        .equals("pages.0.monitors", 2);

    Ok(())
}

#[laravel::test]
async fn reordering_swaps_positions_in_one_save(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let a = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let b = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let c = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let page = public_page(&user, "acme", &[&a, &b, &c]).await?;

    // b and a trade places 0 and 1, c leaves: the deferred unique (page, position) allows the swap.
    app.put(format!("/status-pages/{}", page.id))
        .acting_as(&user)
        .json(json!({ "title": "Yeni ad", "slug": "Acme-Status", "is_public": true, "monitor_ids": [b.id, a.id] }))
        .await
        .assert_redirect_to("/status-pages");

    let page = page.fresh().await?.expect("the page survives");
    assert_eq!(page.title, "Yeni ad");
    assert_eq!(page.slug, "acme-status", "lowercased");
    assert_eq!(page.monitor_ids().await?, vec![b.id, a.id]);

    app.get(format!("/status-pages/{}/edit", page.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("status-pages/Edit")
        .equals("monitor_ids", json!([b.id, a.id]))
        .has_count("monitors", 3);

    Ok(())
}

#[laravel::test]
async fn another_users_monitor_cannot_be_added(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let own = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let foreign = Monitor::factory().create().await?;

    app.post("/status-pages")
        .acting_as(&user)
        .json(json!({ "title": "Acme", "monitor_ids": [own.id, foreign.id] }))
        .await
        .assert_invalid(&["monitor_ids"]);
    app.assert_database_empty("status_pages").await;

    let page = public_page(&user, "acme", &[&own]).await?;
    app.put(format!("/status-pages/{}", page.id))
        .acting_as(&user)
        .json(json!({ "title": "Acme", "slug": "acme", "monitor_ids": [foreign.id] }))
        .await
        .assert_invalid(&["monitor_ids"]);
    assert_eq!(page.monitor_ids().await?, vec![own.id]);

    // A made-up ID is refused the same way.
    app.post("/status-pages")
        .acting_as(&user)
        .json(json!({ "title": "Acme", "monitor_ids": [999_999] }))
        .await
        .assert_invalid(&["monitor_ids"]);

    Ok(())
}

#[laravel::test]
async fn form_rules_reject_bad_slugs_duplicates_and_repeats(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    create!(StatusPage::factory() { slug: "taken" }).await?;

    for slug in ["a--b", "-ab", "ab", "durum_sayfasi", "şirket", "taken"] {
        app.post("/status-pages")
            .acting_as(&user)
            .json(json!({ "title": "Acme", "slug": slug }))
            .await
            .assert_invalid(&["slug"]);
    }
    app.post("/status-pages")
        .acting_as(&user)
        .json(json!({ "title": "Acme", "monitor_ids": [monitor.id, monitor.id] }))
        .await
        .assert_invalid(&["monitor_ids"]);
    app.assert_database_count("status_pages", 1).await;

    Ok(())
}

#[laravel::test]
async fn another_user_gets_not_found_for_every_action(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &owner).create().await?;
    let page = public_page(&owner, "acme", &[&monitor]).await?;
    let stranger = User::factory().create().await?;
    let path = format!("/status-pages/{}", page.id);

    app.get(format!("{path}/edit"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.put(&path)
        .acting_as(&stranger)
        .json(json!({ "title": "Hijacked", "slug": "hijacked", "monitor_ids": [] }))
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&stranger).await.assert_not_found();

    let untouched = page.fresh().await?.expect("the page survives");
    assert_eq!(untouched.title, page.title);
    assert_eq!(untouched.monitor_ids().await?, vec![monitor.id]);

    app.get("/status-pages")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .has_count("pages", 0);

    Ok(())
}

#[laravel::test]
async fn the_owner_deletes_a_page_and_it_leaves_at_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let page = public_page(&user, "acme", &[&monitor]).await?;
    app.get("/status/acme").await.assert_ok();

    app.delete(format!("/status-pages/{}", page.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/status-pages");

    app.assert_model_missing(&page).await;
    app.assert_database_empty("status_page_monitor").await;
    app.assert_model_exists(&monitor).await;
    app.get("/status/acme").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_manage_pages(app: Application) -> laravel::Result<()> {
    app.get("/status-pages").await.assert_redirect_to("/login");
    app.get("/status-pages/create").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_policy_hides_other_users_pages(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let page = create!(StatusPage::factory() { user: &owner }).await?;

    for ability in [StatusPagePolicy::update, StatusPagePolicy::delete] {
        assert_eq!(ability(&owner, &page), Access::allow());
        assert_eq!(ability(&stranger, &page), Access::deny_as_not_found());
    }

    Ok(())
}

// --- The same rules in the database ---

#[laravel::test]
async fn the_database_keeps_monitors_on_their_owners_pages(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let page = create!(StatusPage::factory() { user: &owner }).await?;
    let foreign = Monitor::factory().create().await?;
    let (page_id, monitor_id, owner_id, foreign_owner) = (page.id, foreign.id, owner.id, foreign.user_id);

    // Claiming the page's owner, or the monitor's: either way one of the two keys fails.
    for user_id in [owner_id, foreign_owner] {
        let error = db::query!(
            "INSERT INTO status_page_monitor (status_page_id, monitor_id, user_id, position)
             VALUES ({page_id}, {monitor_id}, {user_id}, 0)"
        )
        .insert()
        .await
        .expect_err("a page may not list another user's monitor");
        assert!(
            error.to_string().contains("_user_id_foreign"),
            "unexpected error: {error}"
        );
    }

    Ok(())
}

#[laravel::test]
async fn the_slug_rule_is_the_same_in_code_and_database(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let user_id = user.id;
    let longest = "a".repeat(64);
    let too_long = "a".repeat(65);
    let samples = [
        ("acme", true),
        ("acme-status-2", true),
        ("a1b", true),
        (longest.as_str(), true),
        (too_long.as_str(), false),
        ("ab", false),
        ("Acme", false),
        ("a--b", false),
        ("-acme", false),
        ("acme-", false),
        ("acme_status", false),
        ("şirket", false),
        ("acme status", false),
    ];

    for (index, (slug, valid)) in samples.into_iter().enumerate() {
        assert_eq!(StatusPage::is_valid_slug(slug), valid, "code disagrees on {slug:?}");
        let title = format!("page {index}");
        let stored = db::query!(
            "INSERT INTO status_pages (user_id, slug, title, created_at, updated_at)
             VALUES ({user_id}, {slug}, {title}, now(), now())"
        )
        .insert()
        .await;
        assert_eq!(stored.is_ok(), valid, "the database disagrees on {slug:?}: {stored:?}");
    }

    Ok(())
}
