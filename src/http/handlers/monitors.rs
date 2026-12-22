//! Monitor CRUD. The list lives on the dashboard, so the resource has no `index`.

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Field, Rule, RuleError, Rules, ValidationRule};
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::monitoring::Monitoring;
use crate::http::handlers::dashboard;
use crate::models::{Check, HttpMethod, Incident, IncidentResolution, Monitor, MonitorPolicy, MonitorStatus, User};
use crate::services::check_targets;

#[laravel::input(fills = Monitor)]
#[validate(authenticated, rules = Self::rules)]
pub struct StoreMonitor {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_length(2048), url, PublicTarget)]
    pub url: String,
    pub method: HttpMethod,
    #[validate(required, AllowedInterval)]
    pub interval_seconds: i32,
    #[validate(required, min_value(100), max_value(30_000))]
    pub timeout_ms: i32,
    #[validate(required, min_value(100), max_value(599))]
    pub expected_status: i32,
    #[serde(default)]
    pub is_active: bool,
}

/// Same fields as [`StoreMonitor`], but only the owner may submit it: a stranger gets the policy's 404
/// before validation runs, so even error messages don't reveal that the monitor exists.
#[laravel::input(fills = Monitor)]
#[validate(authorize(MonitorPolicy::update, route), rules = Self::rules)]
pub struct UpdateMonitor {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_length(2048), url, PublicTarget)]
    pub url: String,
    pub method: HttpMethod,
    #[validate(required, AllowedInterval)]
    pub interval_seconds: i32,
    #[validate(required, min_value(100), max_value(30_000))]
    pub timeout_ms: i32,
    #[validate(required, min_value(100), max_value(599))]
    pub expected_status: i32,
    #[serde(default)]
    pub is_active: bool,
}

impl StoreMonitor {
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(timeout_fits_interval(self.interval_seconds, rules))
    }
}

impl UpdateMonitor {
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(timeout_fits_interval(self.interval_seconds, rules))
    }
}

pub async fn create() -> Page {
    inertia::render("monitors/Create", props! { options => form_options() })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreMonitor>,
) -> laravel::Result<Redirect> {
    let monitor = create!(Monitor {
        user: &user,
        next_check_at: laravel::now(),
        ..form
    })
    .await?;

    Ok(redirect!(show, &monitor))
}

pub async fn show(user: Authenticated<User>, mut monitor: Monitor) -> laravel::Result<Page> {
    user.authorize(MonitorPolicy::view, &monitor).await?;
    monitor.load(Monitor::latest_check).await?;
    let id = monitor.id;

    // Lazy, so the live stream's reload of `monitor` and the incident pager's reload of `incidents`
    // don't recompute the rest...
    Ok(inertia::render(
        "monitors/Show",
        props! {
            monitor,
            chart => inertia::lazy(async move || Check::response_buckets(id, laravel::now().timestamp()).await),
            uptime => inertia::lazy(async move || Check::uptime(id, laravel::now().timestamp()).await),
            incidents => inertia::lazy(async move || incident_page(id).await),
        },
    ))
}

pub async fn edit(user: Authenticated<User>, monitor: Monitor) -> laravel::Result<Page> {
    user.authorize(MonitorPolicy::update, &monitor).await?;

    Ok(inertia::render(
        "monitors/Edit",
        props! { monitor, options => form_options() },
    ))
}

pub async fn update(mut monitor: Monitor, Valid(form): Valid<UpdateMonitor>) -> laravel::Result<Redirect> {
    let before = monitor.clone();

    db::transaction(async |_| {
        update!(monitor { ..form }).await?;

        // An open incident is an outage measured with the old settings; once we measure differently
        // or stop measuring, we can't say it went on or ended, so it closes without a notification.
        let now = laravel::now().timestamp();
        if !monitor.measures_like(&before) {
            update!(monitor {
                status: MonitorStatus::Pending,
                next_check_at: now,
            })
            .await?;
            Incident::close_for(&monitor, now, IncidentResolution::SettingsChanged).await?;
        } else {
            let soonest = Monitor::tick_start(now) + monitor.interval();
            if monitor.next_check_at > soonest {
                update!(monitor { next_check_at: soonest }).await?;
            }
        }

        if before.is_active
            && !monitor.is_active
            && Incident::close_for(&monitor, now, IncidentResolution::Paused)
                .await?
                .is_some()
        {
            update!(monitor {
                status: MonitorStatus::Pending
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    Ok(redirect!(show, &monitor))
}

pub async fn destroy(user: Authenticated<User>, monitor: Monitor) -> laravel::Result<Redirect> {
    user.authorize(MonitorPolicy::delete, &monitor).await?;

    monitor.delete().await?;

    Ok(redirect!(dashboard::show))
}

/// An incident as the detail page lists it, with its length worked out on the server's clock.
#[derive(Serialize)]
pub struct IncidentRow {
    pub id: u64,
    pub started_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
    pub resolution: Option<IncidentResolution>,
    pub cause: String,
    /// Until now while the incident is open.
    pub duration_seconds: i64,
}

pub const INCIDENTS_PER_PAGE: u64 = 10;

async fn incident_page(monitor_id: u64) -> laravel::Result<Paginator<IncidentRow>> {
    let now = laravel::now().timestamp();
    let page = Incident::query()
        .filter(Incident::monitor_id.eq(monitor_id))
        .order_by(Incident::started_at.desc())
        .order_by(Incident::id.desc())
        .paginate(INCIDENTS_PER_PAGE)
        .await?;

    Ok(page.map(|incident| IncidentRow {
        duration_seconds: incident.duration(now).as_secs(),
        id: incident.id,
        started_at: incident.started_at,
        resolved_at: incident.resolved_at,
        resolution: incident.resolution,
        cause: incident.cause,
    }))
}

/// The form's choices come from the server so `Monitor::INTERVALS` stays the only list.
fn form_options() -> Value {
    json!({
        "intervals": Monitor::INTERVALS,
        "methods": [HttpMethod::Get, HttpMethod::Head],
        "max_timeout_ms": Monitor::MAX_TIMEOUT_MS,
        "timeout_margin_ms": Monitor::TIMEOUT_MARGIN_MS,
    })
}

/// A check must end before the next one is due; an interval off the list has its own error...
fn timeout_fits_interval(interval_seconds: i32, rules: Rules) -> Rules {
    if !Monitor::INTERVALS.contains(&interval_seconds) {
        return rules;
    }

    let max = Monitor::max_timeout_ms(interval_seconds);
    rules.field(
        "timeout_ms",
        [Rule::max_value(max).message(format!(
            "{interval_seconds} saniyelik aralıkta zaman aşımı en fazla {max} ms olabilir \
             (bir sonraki kontrolden önce {} ms pay kalmalı).",
            Monitor::TIMEOUT_MARGIN_MS
        ))],
    )
}

/// Only multiples of the 30 s scheduler tick (AGENTS 2.1); the database's CHECK holds the same list.
struct AllowedInterval;

impl ValidationRule for AllowedInterval {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value else {
            return Ok(());
        };

        match value.deserialize::<i32>() {
            Ok(seconds) if Monitor::INTERVALS.contains(&seconds) => Ok(()),
            _ => Err(field.reject(format!(
                "Kontrol aralığı şunlardan biri olmalı: {} saniye.",
                Monitor::INTERVALS.map(|seconds| seconds.to_string()).join(", ")
            ))),
        }
    }
}

/// Refuses the addresses a check would refuse anyway, so the owner hears it on the form rather than
/// from a monitor that is always down. Hostnames are only resolved at check time, by the client.
struct PublicTarget;

impl ValidationRule for PublicTarget {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if laravel::config().section::<Monitoring>().allow_private_targets {
            return Ok(());
        }
        let Some(url) = field
            .value
            .and_then(|value| value.deserialize::<String>().ok())
            .and_then(|url| laravel::http::client::reqwest::Url::parse(&url).ok())
        else {
            return Ok(());
        };

        match check_targets::blocked_reason(&url) {
            None => Ok(()),
            Some(_) => {
                Err(field.reject("Bu adres izlenemez: yerel, özel ağ ya da ayrılmış adreslere istek gönderilmez."))
            }
        }
    }
}
