use std::net::IpAddr;

use laravel::rate_limit::TooManyAttempts;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

/// Traefik's address on the Docker network, as Coolify runs it.
const PROXY: [u8; 4] = [10, 0, 1, 2];
const ALICE: &str = "203.0.113.7";
const BOB: &str = "198.51.100.9";

/// Guests' stream requests are limited to 60 a minute by IP, and end at once with a 401.
const LIMIT: usize = 60;

fn behind_traefik() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "10.0.0.0/8")
        .create()
}

fn on_laravel_cloud() -> Application {
    app::testing::configure().with_env("LARAVEL_CLOUD", "true").create()
}

async fn guest_redirect(app: &Application) -> String {
    let response = app
        .get("/dashboard")
        .with_ip(PROXY)
        .header("x-forwarded-proto", "https")
        .await;
    response.header("location").unwrap_or_default().to_owned()
}

async fn stream(app: &Application, from: impl Into<IpAddr>, forwarded_for: &str) -> TestResponse {
    app.get("/dashboard/stream")
        .with_ip(from)
        .header("x-forwarded-for", forwarded_for)
        .await
}

#[laravel::test(app = behind_traefik)]
async fn behind_a_trusted_proxy_each_client_has_its_own_limit(app: Application) -> laravel::Result<()> {
    for _ in 0..LIMIT {
        stream(&app, PROXY, ALICE).await.assert_unauthorized();
    }
    stream(&app, PROXY, ALICE)
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();

    stream(&app, PROXY, BOB).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn without_trusted_proxies_every_client_shares_the_proxys_limit(app: Application) -> laravel::Result<()> {
    // The problem the setting solves: Traefik's address is all the application sees.
    for _ in 0..LIMIT {
        stream(&app, PROXY, ALICE).await.assert_unauthorized();
    }

    stream(&app, PROXY, BOB).await.assert_status(429);

    Ok(())
}

#[laravel::test(app = behind_traefik)]
async fn a_client_cannot_escape_its_limit_by_forging_the_header(app: Application) -> laravel::Result<()> {
    // Connecting directly, not through the proxy: its X-Forwarded-For is thrown away.
    let client = [192, 0, 2, 50];
    for n in 0..LIMIT {
        stream(&app, client, &format!("203.0.113.{n}"))
            .await
            .assert_unauthorized();
    }

    stream(&app, client, "198.51.100.200").await.assert_status(429);

    Ok(())
}

#[laravel::test(app = behind_traefik)]
async fn the_real_client_is_the_nearest_untrusted_address(app: Application) -> laravel::Result<()> {
    // A client that writes its own X-Forwarded-For ahead of Traefik's entry can't pose as another.
    for n in 0..LIMIT {
        stream(&app, PROXY, &format!("203.0.113.{n}, {ALICE}"))
            .await
            .assert_unauthorized();
    }

    stream(&app, PROXY, &format!("198.51.100.1, {ALICE}"))
        .await
        .assert_status(429);
    stream(&app, PROXY, BOB).await.assert_unauthorized();

    Ok(())
}

#[laravel::test(app = on_laravel_cloud)]
async fn on_laravel_cloud_the_calling_proxy_is_trusted_without_a_list(app: Application) -> laravel::Result<()> {
    // Cloud's load balancer addresses aren't published, so an empty TRUSTED_PROXIES must leave the
    // framework's Cloud default in place: redirects stay on https and each guest has its own limit.
    let location = guest_redirect(&app).await;
    assert!(location.starts_with("https://"), "redirected to {location}");

    for _ in 0..LIMIT {
        stream(&app, PROXY, ALICE).await.assert_unauthorized();
    }
    stream(&app, PROXY, BOB).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn elsewhere_an_empty_list_ignores_forwarded_headers(app: Application) -> laravel::Result<()> {
    let location = guest_redirect(&app).await;
    assert!(location.starts_with("http://"), "redirected to {location}");

    Ok(())
}
