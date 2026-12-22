use laravel::notification;

use crate::mail::{MonitorDownEmail, MonitorRecoveredEmail};
use crate::models::{Incident, Monitor, User};

/// Sent once per outage, when its incident opens.
pub struct MonitorDown {
    pub monitor: Monitor,
    pub incident: Incident,
}

#[notification]
impl MonitorDown {
    fn mail(&self, _user: &User) -> laravel::Result<MonitorDownEmail> {
        MonitorDownEmail::new(&self.monitor, &self.incident)
    }
}

/// Sent when an outage's incident closes because the site answered again.
pub struct MonitorRecovered {
    pub monitor: Monitor,
    pub incident: Incident,
}

#[notification]
impl MonitorRecovered {
    fn mail(&self, _user: &User) -> laravel::Result<MonitorRecoveredEmail> {
        MonitorRecoveredEmail::new(&self.monitor, &self.incident)
    }
}
