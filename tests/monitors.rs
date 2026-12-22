use laravel::auth::Access;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::models::{HttpMethod, Monitor, MonitorPolicy, MonitorStatus, User};

fn form<'a>(overrides: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields = vec![
        ("name", "Docs"),
        ("url", "https://laravel.com"),
        ("method", "HEAD"),
        ("interval_seconds", "30"),
        ("timeout_ms", "2000"),
        ("expected_status", "204"),
        ("is_active", "on"),
    ];
    for (key, value) in overrides {
        match fields.iter_mut().find(|(field, _)| field == key) {
            Some(field) => field.1 = value,
            None => fields.push((key, value)),
        }
    }
    fields.retain(|(_, value)| *value != "<omit>");
    fields
}

async fn only_monitor() -> laravel::Result<Monitor> {
    Ok(Monitor::query().first().await?.expect("a monitor was stored"))
}

#[laravel::test]
async fn the_owner_can_create_a_monitor(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = User::factory().create().await?;

    let response = app.post("/monitors").acting_as(&user).form(form(&[])).await;

    let monitor = only_monitor().await?;
    response.assert_redirect_to(format!("/monitors/{}", monitor.id));
    assert_eq!(monitor.user_id, user.id);
    assert_eq!(monitor.name, "Docs");
    assert_eq!(monitor.method, HttpMethod::Head);
    assert_eq!(monitor.interval_seconds, 30);
    assert_eq!(monitor.timeout_ms, 2000);
    assert_eq!(monitor.expected_status, 204);
    assert!(monitor.is_active);
    assert_eq!(monitor.status, MonitorStatus::Pending);
    assert_eq!(monitor.next_check_at, laravel::now().timestamp(), "due right away");

    Ok(())
}

#[laravel::test]
async fn the_form_cannot_set_the_owner_or_the_status(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let other_id = other.id.to_string();

    app.post("/monitors")
        .acting_as(&user)
        .form(form(&[("user_id", &other_id), ("status", "up")]))
        .await
        .assert_redirect();

    let monitor = only_monitor().await?;
    assert_eq!(monitor.user_id, user.id);
    assert_eq!(monitor.status, MonitorStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn the_owner_can_view_edit_update_and_delete(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;
    let path = format!("/monitors/{}", monitor.id);

    app.get(&path)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("monitors/Show")
        .equals("monitor.id", monitor.id);

    app.get(format!("{path}/edit"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("monitors/Edit")
        .equals("monitor.id", monitor.id)
        .equals("options.intervals", json!(Monitor::INTERVALS))
        .equals("options.methods", json!(["GET", "HEAD"]));

    // An unchecked checkbox isn't sent at all: the monitor gets paused.
    app.put(&path)
        .acting_as(&user)
        .form(form(&[
            ("name", "Renamed"),
            ("interval_seconds", "600"),
            ("is_active", "<omit>"),
        ]))
        .await
        .assert_redirect_to(&path);

    let updated = monitor.fresh().await?.expect("monitor still exists");
    assert_eq!(updated.name, "Renamed");
    assert_eq!(updated.interval_seconds, 600);
    assert!(!updated.is_active);

    app.delete(&path)
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    app.assert_model_missing(&updated).await;

    Ok(())
}

#[laravel::test]
async fn another_user_gets_not_found_for_every_action(app: Application) -> laravel::Result<()> {
    let monitor = Monitor::factory().create().await?;
    let stranger = User::factory().create().await?;
    let path = format!("/monitors/{}", monitor.id);

    app.get(&path).acting_as(&stranger).await.assert_not_found();
    app.get(format!("{path}/edit"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.put(&path)
        .acting_as(&stranger)
        .form(form(&[("name", "Hijacked")]))
        .await
        .assert_not_found();
    // Invalid input too: the policy runs before validation, so no error message leaks either...
    app.put(&path)
        .acting_as(&stranger)
        .form(form(&[("interval_seconds", "45")]))
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&stranger).await.assert_not_found();

    let untouched = monitor.fresh().await?.expect("the monitor survives");
    assert_eq!(untouched.name, monitor.name);

    // Same answer as for an ID that doesn't exist at all.
    app.get("/monitors/999999")
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_dashboard_lists_only_the_users_own_monitors(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mine = Monitor::factory().for_(Monitor::user, &user).create().await?;
    Monitor::factory().count(2).create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Dashboard")
        .has_count("monitors", 1)
        .equals("monitors.0.id", mine.id);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let monitor = Monitor::factory().create().await?;

    app.get("/monitors/create").await.assert_redirect_to("/login");
    app.get(format!("/monitors/{}", monitor.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn only_http_and_https_urls_are_accepted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for url in [
        "ftp://example.com",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "example.com",
        "https://",
    ] {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(form(&[("url", url)]))
            .await
            .assert_redirect_back_with_errors(&["url"])
            .assert_valid(&["name", "interval_seconds"]);
    }

    app.assert_database_empty("monitors").await;

    Ok(())
}

#[laravel::test]
async fn an_interval_off_the_list_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &user).create().await?;

    for interval in ["45", "0", "-30", "abc"] {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(form(&[("interval_seconds", interval)]))
            .await
            .assert_redirect_back_with_errors(&["interval_seconds"]);
    }

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .from(&format!("/monitors/{}/edit", monitor.id))
        .form(form(&[("interval_seconds", "45")]))
        .await
        .assert_redirect_back_with_errors(&["interval_seconds"])
        .assert_invalid_messages(&[("interval_seconds", "30, 60, 120, 300, 600")]);

    Ok(())
}

#[laravel::test]
async fn the_form_and_the_database_agree_on_the_limits(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let expected_statuses = [(99, false), (100, true), (599, true), (600, false)];
    for (code, allowed) in expected_statuses {
        let value = code.to_string();
        let response = app
            .post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(form(&[("expected_status", &value)]))
            .await;
        let stored = create!(Monitor::factory() { expected_status: code }).await;

        if allowed {
            response.assert_redirect().assert_valid(&[]);
            stored?;
        } else {
            response.assert_redirect_back_with_errors(&["expected_status"]);
            let error = stored.expect_err("the database refuses it too");
            assert!(error.to_string().contains("monitors_expected_status_check"), "{error}");
        }
    }

    let urls = [
        ("http://a.test", true),
        ("HTTPS://a.test", true),
        ("ftp://a.test", false),
    ];
    for (url, allowed) in urls {
        let response = app
            .post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(form(&[("url", url)]))
            .await;
        let stored = create!(Monitor::factory() { url: url }).await;

        if allowed {
            response.assert_redirect().assert_valid(&[]);
            stored?;
        } else {
            response.assert_redirect_back_with_errors(&["url"]);
            let error = stored.expect_err("the database refuses it too");
            assert!(error.to_string().contains("monitors_url_scheme_check"), "{error}");
        }
    }

    Ok(())
}

#[laravel::test]
async fn timeouts_stay_within_the_checker_limits(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for timeout in ["99", "30001"] {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(form(&[("timeout_ms", timeout)]))
            .await
            .assert_redirect_back_with_errors(&["timeout_ms"]);
    }

    Ok(())
}

#[laravel::test]
async fn the_policy_hides_other_users_monitors(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let monitor = Monitor::factory().for_(Monitor::user, &owner).create().await?;

    for ability in [MonitorPolicy::view, MonitorPolicy::update, MonitorPolicy::delete] {
        assert_eq!(ability(&owner, &monitor), Access::allow());
        assert_eq!(ability(&stranger, &monitor), Access::deny_as_not_found());
    }

    Ok(())
}

/// A down monitor whose fields match `form(&[])`, so each test changes exactly one setting.
async fn checked_monitor(user: &User, interval: i32) -> laravel::Result<Monitor> {
    let next = Monitor::tick_start(laravel::now().timestamp()) + 30.seconds();
    Monitor::factory()
        .for_(Monitor::user, user)
        .down()
        .every(interval)
        .state(move |monitor, _| {
            monitor
                .name("Docs")
                .url("https://laravel.com")
                .method(HttpMethod::Head)
                .timeout_ms(2000)
                .expected_status(204)
                .next_check_at(next)
        })
        .create()
        .await
}

#[laravel::test]
async fn changing_what_is_measured_resets_the_status(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = User::factory().create().await?;

    for change in [
        ("url", "https://laravel.com/docs"),
        ("method", "GET"),
        ("expected_status", "200"),
        ("timeout_ms", "10000"),
    ] {
        let monitor = checked_monitor(&user, 30).await?;

        app.put(format!("/monitors/{}", monitor.id))
            .acting_as(&user)
            .form(form(&[change]))
            .await
            .assert_redirect();

        let monitor = monitor.fresh().await?.expect("monitor still exists");
        assert_eq!(monitor.status, MonitorStatus::Pending, "{change:?}");
        assert_eq!(
            monitor.next_check_at,
            laravel::now().timestamp(),
            "checked with {change:?} at the next tick"
        );
    }

    Ok(())
}

#[laravel::test]
async fn other_edits_keep_the_status_and_the_schedule(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = User::factory().create().await?;

    for change in [("name", "Renamed"), ("interval_seconds", "60"), ("is_active", "<omit>")] {
        let monitor = checked_monitor(&user, 30).await?;

        app.put(format!("/monitors/{}", monitor.id))
            .acting_as(&user)
            .form(form(&[change]))
            .await
            .assert_redirect();

        let updated = monitor.fresh().await?.expect("monitor still exists");
        assert_eq!(updated.status, MonitorStatus::Down, "{change:?}");
        assert_eq!(updated.next_check_at, monitor.next_check_at, "{change:?}");
    }

    Ok(())
}

#[laravel::test]
async fn a_shorter_interval_brings_the_next_check_closer(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = User::factory().create().await?;
    let monitor = checked_monitor(&user, 600).await?;
    let mut monitor = monitor.fresh().await?.expect("monitor exists");
    update!(monitor {
        next_check_at: laravel::now().timestamp() + 9.minutes()
    })
    .await?;

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(form(&[]))
        .await
        .assert_redirect();

    let updated = monitor.fresh().await?.expect("monitor still exists");
    let next_tick = Monitor::tick_start(laravel::now().timestamp()) + 30.seconds();
    assert_eq!(
        updated.next_check_at, next_tick,
        "the tick 30 s from the current one, on the grid"
    );
    assert_eq!(
        updated.status,
        MonitorStatus::Down,
        "the measurement itself didn't change"
    );

    Ok(())
}

#[laravel::test]
async fn the_form_and_the_database_agree_on_the_timeout_margin(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let cases = [(30, 25_000, true), (30, 25_001, false), (600, 30_000, true)];
    for (interval, timeout, allowed) in cases {
        let (interval_value, timeout_value) = (interval.to_string(), timeout.to_string());
        let response = app
            .post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(form(&[
                ("interval_seconds", &interval_value),
                ("timeout_ms", &timeout_value),
            ]))
            .await;
        let stored = create!(Monitor::factory() { interval_seconds: interval, timeout_ms: timeout }).await;

        if allowed {
            response.assert_redirect().assert_valid(&[]);
            stored?;
        } else {
            response.assert_redirect_back_with_errors(&["timeout_ms"]);
            let error = stored.expect_err("the database refuses it too");
            assert!(
                error.to_string().contains("monitors_timeout_fits_interval_check"),
                "{error}"
            );
        }
    }

    Ok(())
}

#[laravel::test]
async fn an_edit_cannot_shrink_the_interval_below_the_timeout(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let monitor = checked_monitor(&user, 60).await?;
    let path = format!("/monitors/{}", monitor.id);

    app.put(&path)
        .acting_as(&user)
        .from(&format!("{path}/edit"))
        .form(form(&[("interval_seconds", "30"), ("timeout_ms", "25001")]))
        .await
        .assert_redirect_back_with_errors(&["timeout_ms"])
        .assert_invalid_messages(&[(
            "timeout_ms",
            "30 saniyelik aralıkta zaman aşımı en fazla 25000 ms olabilir (bir sonraki kontrolden önce 5000 ms pay kalmalı).",
        )]);

    let unchanged = monitor.fresh().await?.expect("monitor still exists");
    assert_eq!(unchanged.interval_seconds, 60);

    Ok(())
}

#[laravel::test]
async fn the_form_offers_the_same_timeout_limits(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/monitors/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("options.max_timeout_ms", Monitor::MAX_TIMEOUT_MS)
        .equals("options.timeout_margin_ms", Monitor::TIMEOUT_MARGIN_MS);

    let longest = Monitor::INTERVALS.map(Monitor::max_timeout_ms);
    assert_eq!(longest, [25_000, 30_000, 30_000, 30_000, 30_000]);
    assert_eq!(Monitor::MAX_TIMEOUT_MS, 30_000, "the forms' max_value(30_000) literal");

    Ok(())
}
