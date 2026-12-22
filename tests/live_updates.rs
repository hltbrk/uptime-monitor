use std::io::{Read, Write};
use std::net::TcpListener;
use std::pin::Pin;
use std::sync::mpsc;
use std::thread;

use laravel::http::client;
use laravel::model::{create, update};
use laravel::stream::{Stream, StreamExt};
use laravel::task;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use app::events::CheckCompleted;
use app::jobs::RunCheck;
use app::models::{Check, Monitor, MonitorStatus, User};

type Updates = Pin<Box<dyn Stream<Item = CheckCompleted> + Send>>;

const URL: &str = "https://example.test/health";

fn current_tick() -> Timestamp {
    Monitor::current_tick(laravel::now().timestamp())
}

async fn monitor_of(user: &User) -> laravel::Result<Monitor> {
    Monitor::factory()
        .for_(Monitor::user, user)
        .state(|monitor, _| monitor.url(URL))
        .create()
        .await
}

async fn subscribe(user: &User) -> laravel::Result<Updates> {
    Ok(Box::pin(CheckCompleted::subscribe(user).await?))
}

/// The next update. It is already published when this is called, so the limit only turns a bug
/// into a failure instead of a hung test.
async fn next(updates: &mut Updates) -> laravel::Result<CheckCompleted> {
    Ok(task::timeout(5.seconds(), updates.next())
        .await?
        .expect("the subscription is open"))
}

/// A marker published after the event under test. Redis delivers a channel's messages in the order
/// they were published, so if the marker comes first, nothing came before it.
async fn publish_marker(user: &User) -> laravel::Result<CheckCompleted> {
    let marker = CheckCompleted {
        monitor_id: 0,
        status: MonitorStatus::Pending,
        ok: false,
        status_code: None,
        response_ms: None,
        checked_at: laravel::now().timestamp(),
    };
    marker.publish(user.id).await?;

    Ok(marker)
}

async fn run(monitor: Monitor) -> laravel::Result<()> {
    RunCheck {
        monitor,
        tick: current_tick(),
    }
    .dispatch_sync()
    .await
}

/// EventSource follows a redirect to the login page and treats the HTML as a failed stream, which the
/// page can't tell from a dropped connection. A plain 401 lets it stop retrying.
#[laravel::test]
async fn a_guest_gets_401_instead_of_the_login_page(app: Application) {
    app.get("/dashboard/stream")
        .header("accept", "text/event-stream")
        .await
        .assert_status(401)
        .assert_header_missing("location");
}

#[laravel::test]
async fn a_session_that_ended_gets_401(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;
    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;
    login.assert_redirect_to("/dashboard");
    let logout = app.post("/logout").with_cookies_from(&login).await;

    // A session that still worked would open a stream that never ends; the limit turns that into a failure.
    let stream = app
        .get("/dashboard/stream")
        .header("accept", "text/event-stream")
        .with_cookies_from(&logout);
    task::timeout(5.seconds(), stream).await?.assert_status(401);

    Ok(())
}

#[laravel::test]
async fn a_stored_check_reaches_its_owners_stream(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let _http = client::fake().with("example.test/*", 500).prevent_stray_requests();
    let owner = User::factory().create().await?;
    let monitor = monitor_of(&owner).await?;
    let mut updates = subscribe(&owner).await?;

    run(monitor.clone()).await?;

    let check = Check::query().first().await?.expect("a check was stored");
    let update = next(&mut updates).await?;
    assert_eq!(
        update,
        CheckCompleted {
            monitor_id: monitor.id,
            status: MonitorStatus::Down,
            ok: false,
            status_code: Some(500),
            response_ms: check.response_ms,
            checked_at: laravel::now().timestamp(),
        }
    );
    assert_eq!(
        update.checked_at, check.checked_at,
        "the stream says what the database has"
    );

    Ok(())
}

#[laravel::test]
async fn other_users_never_see_the_check(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.test/*", 200).prevent_stray_requests();
    let owner = User::factory().create().await?;
    let intruder = User::factory().create().await?;
    let monitor = monitor_of(&owner).await?;
    let mut owners = subscribe(&owner).await?;
    let mut intruders = subscribe(&intruder).await?;

    run(monitor.clone()).await?;
    let marker = publish_marker(&intruder).await?;

    assert_eq!(next(&mut owners).await?.monitor_id, monitor.id);
    assert_eq!(
        next(&mut intruders).await?,
        marker,
        "only the marker reached the intruder"
    );

    Ok(())
}

/// A local server that answers its one request only when released, so a test can edit a monitor
/// while its check is in flight.
struct HeldServer {
    url: String,
    received: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
}

fn held_server() -> std::io::Result<HeldServer> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/", listener.local_addr()?);
    let (received_tx, received) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    thread::spawn(move || {
        let (mut socket, _) = listener.accept().expect("the check connects");
        let _ = socket.read(&mut [0; 4096]);
        let _ = received_tx.send(());
        let _ = released.recv();
        let _ = socket.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    });

    Ok(HeldServer { url, received, release })
}

/// Checks may reach this machine, as in local development: the held server is a local socket.
fn app_allowing_private_targets() -> Application {
    app::testing::configure()
        .with_env("MONITOR_ALLOW_PRIVATE_TARGETS", "true")
        .create()
}

#[laravel::test(app = app_allowing_private_targets)]
async fn a_result_discarded_mid_flight_is_not_published(_app: Application) -> laravel::Result<()> {
    let server = held_server()?;
    let _http = client::fake()
        .allow_stray_requests([format!("{}*", server.url)])
        .prevent_stray_requests();
    let owner = User::factory().create().await?;
    let url = server.url.clone();
    let mut monitor = Monitor::factory()
        .for_(Monitor::user, &owner)
        .state(move |monitor, _| monitor.url(url.clone()).timeout_ms(2000))
        .create()
        .await?;
    let mut updates = subscribe(&owner).await?;

    let check = task::spawn(run(monitor.clone()));
    let received = server.received;
    task::spawn_blocking(move || received.recv_timeout(std::time::Duration::from_secs(5)))
        .await
        .expect("the waiting thread finishes")
        .expect("the check reached the server");
    // The worker loaded the monitor before the request; this edit lands while it waits.
    update!(monitor { timeout_ms: 3000 }).await?;
    let _ = server.release.send(());
    check.await.expect("the check finishes")?;
    let marker = publish_marker(&owner).await?;

    assert_eq!(Check::query().count().await?, 0, "the result was discarded");
    assert_eq!(
        next(&mut updates).await?,
        marker,
        "nothing was published before the marker"
    );

    Ok(())
}

fn app_without_redis() -> Application {
    // Nothing listens on port 1, so every Redis command fails at once.
    app::testing::configure()
        .with_env("REDIS_URL", "redis://127.0.0.1:1")
        .create()
}

#[laravel::test(app = app_without_redis)]
async fn a_redis_outage_does_not_lose_the_check(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.test/*", 200).prevent_stray_requests();
    let monitor = monitor_of(&User::factory().create().await?).await?;

    run(monitor.clone()).await?;

    assert_eq!(Check::query().count().await?, 1);
    assert_eq!(Monitor::find_or_fail(monitor.id).await?.status, MonitorStatus::Up);

    Ok(())
}

#[laravel::test]
async fn the_dashboard_starts_from_each_monitors_latest_check(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut checked = monitor_of(&user).await?;
    let mut unchecked = monitor_of(&user).await?;
    update!(checked { name: "A" }).await?;
    update!(unchecked { name: "B" }).await?;
    let at = laravel::now().timestamp();
    for (response_ms, checked_at) in [(900, at - 60.seconds()), (120, at)] {
        Check::factory()
            .for_(Check::monitor, &checked)
            .state(move |check, _| check.response_ms(response_ms).checked_at(checked_at))
            .create()
            .await?;
    }

    let page = app.get("/dashboard").acting_as(&user).await.assert_inertia();
    // The page reloads just this prop each time its stream (re)subscribes.
    let reloaded = page.reload_only(&["monitors"]).await;

    for page in [&page, &reloaded] {
        page.component("Dashboard")
            .has_count("monitors", 2)
            .equals("monitors.0.id", checked.id)
            .equals("monitors.0.latest_check.response_ms", 120)
            .equals("monitors.1.id", unchecked.id)
            .equals("monitors.1.latest_check", serde_json::Value::Null);
    }

    Ok(())
}
