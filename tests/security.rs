use std::io::ErrorKind;
use std::net::{IpAddr, TcpListener};

use laravel::http::client;
use laravel::http::client::reqwest::Url;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;

use app::jobs::RunCheck;
use app::models::{Check, Monitor, MonitorStatus, User};
use app::services::check_targets::{self, Blocked, PublicOnlyResolver};
use laravel::http::client::reqwest::dns::{Name, Resolve};

fn app_allowing_private_targets() -> Application {
    app::testing::configure()
        .with_env("MONITOR_ALLOW_PRIVATE_TARGETS", "true")
        .create()
}

fn form(url: &str) -> Vec<(&'static str, String)> {
    vec![
        ("name", "Docs".to_owned()),
        ("url", url.to_owned()),
        ("method", "GET".to_owned()),
        ("interval_seconds", "60".to_owned()),
        ("timeout_ms", "2000".to_owned()),
        ("expected_status", "200".to_owned()),
        ("is_active", "on".to_owned()),
    ]
}

/// A socket on this machine that counts connections without answering them.
fn local_socket() -> std::io::Result<TcpListener> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

fn was_connected(listener: &TcpListener) -> bool {
    match listener.accept() {
        Ok(_) => true,
        Err(error) if error.kind() == ErrorKind::WouldBlock => false,
        Err(error) => panic!("accept failed: {error}"),
    }
}

async fn check_once(url: String, timeout_ms: i32) -> laravel::Result<(Monitor, Check)> {
    let monitor = Monitor::factory()
        .state(move |monitor, _| monitor.url(url.clone()).timeout_ms(timeout_ms))
        .create()
        .await?;
    let id = monitor.id;
    let tick = Monitor::current_tick(laravel::now().timestamp());
    RunCheck { monitor, tick }.dispatch_sync().await?;

    let check = Check::query()
        .filter(Check::monitor_id.eq(id))
        .first()
        .await?
        .expect("a check was stored");
    Ok((Monitor::find_or_fail(id).await?, check))
}

// --- Which addresses count as public ---

#[laravel::test]
async fn only_public_unicast_addresses_are_allowed(_app: Application) -> laravel::Result<()> {
    let refused = [
        "127.0.0.1",
        "127.255.255.254",
        "0.0.0.0",
        "0.1.2.3",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "169.254.169.254", // cloud metadata endpoint
        "100.64.0.1",      // carrier-grade NAT
        "192.0.0.8",
        "192.0.2.1",
        "198.18.0.1",
        "224.0.0.1",
        "240.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "fe80::1",
        "fc00::1",
        "fd12:3456::1",
        "fec0::1",
        "ff02::1",
        "2001:db8::1",
        "64:ff9b::7f00:1",
        "::127.0.0.1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
        "::ffff:10.0.0.1",
    ];
    let allowed = [
        "8.8.8.8",
        "1.1.1.1",
        "93.184.216.34",
        "172.32.0.1",
        "100.128.0.1",
        "2606:4700:4700::1111",
        "2a00:1450:4001::200e",
        "::ffff:8.8.8.8",
    ];

    for address in refused {
        let ip: IpAddr = address.parse().unwrap();
        assert!(!check_targets::is_public(ip), "{address} should be refused");
    }
    for address in allowed {
        let ip: IpAddr = address.parse().unwrap();
        assert!(check_targets::is_public(ip), "{address} should be allowed");
    }

    Ok(())
}

#[laravel::test]
async fn urls_naming_local_hosts_are_blocked_before_any_lookup(_app: Application) -> laravel::Result<()> {
    let blocked = [
        "http://127.0.0.1/",
        "http://2130706433/", // 127.0.0.1 as one number; the URL parser normalises it
        "http://0x7f.0.0.1/",
        "http://127.1/",
        "http://[::1]:8080/",
        "http://[::ffff:169.254.169.254]/",
        "http://169.254.169.254/latest/meta-data/",
        "http://localhost:8080/",
        "http://LOCALHOST./",
        "http://app.localhost/",
    ];
    for url in blocked {
        let parsed = Url::parse(url).unwrap();
        assert!(
            check_targets::blocked_reason(&parsed).is_some(),
            "{url} should be blocked"
        );
    }
    // Hostnames other than localhost are judged after resolution, by the resolver.
    for url in [
        "https://laravel.com/",
        "http://8.8.8.8/",
        "http://localhost.example.com/",
    ] {
        let parsed = Url::parse(url).unwrap();
        assert_eq!(check_targets::blocked_reason(&parsed), None, "{url} should pass");
    }

    Ok(())
}

#[laravel::test]
async fn names_that_resolve_only_to_local_addresses_get_no_address(_app: Application) -> laravel::Result<()> {
    // What a DNS answer pointing at this machine (rebinding, a redirect hop) runs into: the resolver
    // sees every name a request connects to, after the URL checks.
    for host in ["localhost", "127.0.0.1"] {
        let name: Name = host.parse().unwrap();
        let error = match PublicOnlyResolver.resolve(name).await {
            Ok(addresses) => panic!("{host} resolved to {:?}", addresses.collect::<Vec<_>>()),
            Err(error) => error,
        };
        assert_eq!(error.downcast_ref::<Blocked>(), Some(&Blocked(host.to_owned())));
    }

    Ok(())
}

// --- Real requests: the checks never reach this machine ---

#[laravel::test]
async fn a_check_never_connects_to_a_local_address(_app: Application) -> laravel::Result<()> {
    let socket = local_socket()?;
    let port = socket.local_addr()?.port();
    // Real requests for these two URLs only: the fake lets them through to the network...
    let literal = format!("http://127.0.0.1:{port}/");
    let named = format!("http://localhost:{port}/");
    let _http = client::fake()
        .allow_stray_requests([format!("{literal}*"), format!("{named}*")])
        .prevent_stray_requests();

    // An IP in the URL is refused before any request; a hostname is refused by the resolver.
    for url in [literal, named] {
        let (monitor, check) = check_once(url.clone(), 2000).await?;

        assert_eq!(monitor.status, MonitorStatus::Down, "{url}");
        assert!(!check.ok);
        assert_eq!(check.status_code, None);
        let error = check.error.unwrap_or_default();
        assert!(error.starts_with(Blocked::PREFIX), "{url} gave {error:?}");
    }
    assert!(!was_connected(&socket), "a check reached the local socket");

    Ok(())
}

#[laravel::test(app = app_allowing_private_targets)]
async fn development_may_allow_local_targets(_app: Application) -> laravel::Result<()> {
    let socket = local_socket()?;
    let url = format!("http://localhost:{}/", socket.local_addr()?.port());
    let _http = client::fake()
        .allow_stray_requests([format!("{url}*")])
        .prevent_stray_requests();

    let (_, check) = check_once(url, 200).await?;

    assert_eq!(check.error.as_deref(), Some("timeout"), "it connected and waited");
    assert!(was_connected(&socket));

    Ok(())
}

// --- The form refuses what the checks would refuse ---

#[laravel::test]
async fn the_form_refuses_local_and_private_urls(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for url in [
        "http://127.0.0.1:8080/",
        "http://localhost/",
        "http://169.254.169.254/latest/meta-data/",
        "http://[::1]/",
        "http://10.0.0.5/admin",
    ] {
        app.post("/monitors")
            .acting_as(&user)
            .form(form(url))
            .await
            .assert_invalid_messages(&[("url", "Bu adres izlenemez")]);
    }
    app.assert_database_empty("monitors").await;

    app.post("/monitors")
        .acting_as(&user)
        .form(form("https://laravel.com"))
        .await
        .assert_redirect();
    app.assert_database_count("monitors", 1).await;

    Ok(())
}

#[laravel::test(app = app_allowing_private_targets)]
async fn development_may_save_local_urls(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(form("http://127.0.0.1:59200/"))
        .await
        .assert_redirect();
    app.assert_database_count("monitors", 1).await;

    Ok(())
}

// --- Rate limits ---

#[laravel::test]
async fn creating_monitors_is_limited_per_user(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    for _ in 0..10 {
        app.post("/monitors")
            .acting_as(&user)
            .form(form("https://laravel.com"))
            .await
            .assert_redirect();
    }
    app.post("/monitors")
        .acting_as(&user)
        .form(form("https://laravel.com"))
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();
    app.post("/monitors")
        .acting_as(&other)
        .form(form("https://laravel.com"))
        .await
        .assert_redirect();

    // Ten a minute: the bucket gives one back every six seconds.
    app.travel(6.seconds());
    app.post("/monitors")
        .acting_as(&user)
        .form(form("https://laravel.com"))
        .await
        .assert_redirect();
    app.assert_database_count("monitors", 12).await;

    Ok(())
}

#[laravel::test]
async fn the_stream_endpoint_is_rate_limited(app: Application) -> laravel::Result<()> {
    // As a guest, so each attempt ends at once with the stream's own 401.
    for _ in 0..60 {
        app.get("/dashboard/stream").await.assert_unauthorized();
    }

    app.get("/dashboard/stream")
        .await
        .assert_status(429)
        .assert_error::<TooManyAttempts>();

    Ok(())
}
