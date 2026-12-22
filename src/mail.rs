use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp};

use crate::http::handlers::monitors;
use crate::models::{Incident, Monitor};

#[derive(Mailable)]
#[mail(subject = "{monitor_name} erişilemiyor")]
pub struct MonitorDownEmail {
    pub monitor_name: String,
    pub url: String,
    pub cause: String,
    pub started_at: String,
    pub link: String,
}

impl MonitorDownEmail {
    pub fn new(monitor: &Monitor, incident: &Incident) -> laravel::Result<Self> {
        Ok(Self {
            monitor_name: monitor.name.clone(),
            url: monitor.url.clone(),
            cause: incident.cause.clone(),
            started_at: utc(incident.started_at),
            link: route!(monitors::show, monitor)?,
        })
    }
}

#[derive(Mailable)]
#[mail(subject = "{monitor_name} yeniden erişilebilir")]
pub struct MonitorRecoveredEmail {
    pub monitor_name: String,
    pub url: String,
    pub started_at: String,
    pub resolved_at: String,
    pub downtime: String,
    pub link: String,
}

impl MonitorRecoveredEmail {
    pub fn new(monitor: &Monitor, incident: &Incident) -> laravel::Result<Self> {
        let resolved_at = incident.resolved_at.unwrap_or(incident.started_at);

        Ok(Self {
            monitor_name: monitor.name.clone(),
            url: monitor.url.clone(),
            started_at: utc(incident.started_at),
            resolved_at: utc(resolved_at),
            downtime: downtime(incident.duration(resolved_at)),
            link: route!(monitors::show, monitor)?,
        })
    }
}

/// Times are shown in UTC, like the scheduler's: users have no time zone setting yet.
fn utc(time: Timestamp) -> String {
    time.strftime("%Y-%m-%d %H:%M:%S UTC").to_string()
}

/// "1 sa 5 dk 20 sn"; whole seconds, since checks are 30 s apart at best.
pub fn downtime(duration: SignedDuration) -> String {
    let seconds = duration.as_secs().max(0);
    let (hours, minutes, seconds) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);

    match (hours, minutes) {
        (0, 0) => format!("{seconds} sn"),
        (0, _) => format!("{minutes} dk {seconds} sn"),
        _ => format!("{hours} sa {minutes} dk {seconds} sn"),
    }
}
