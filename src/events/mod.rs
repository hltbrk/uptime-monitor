use laravel::db;
use laravel::event::Event;
use laravel::redis;
use laravel::stream::{Stream, StreamExt};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Check, Monitor, MonitorStatus, User};

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// A stored check, as the owner's open dashboards need it to redraw that monitor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckCompleted {
    pub monitor_id: u64,
    pub status: MonitorStatus,
    pub ok: bool,
    pub status_code: Option<i32>,
    pub response_ms: Option<i32>,
    pub checked_at: Timestamp,
}

impl CheckCompleted {
    pub fn new(monitor: &Monitor, check: &Check) -> Self {
        Self {
            monitor_id: monitor.id,
            status: monitor.status,
            ok: check.ok,
            status_code: check.status_code,
            response_ms: check.response_ms,
            checked_at: check.checked_at,
        }
    }

    /// Tell the owner's open dashboards. Call it only after the check is committed, so a page
    /// never shows a result the database doesn't have.
    pub async fn publish(&self, owner_id: u64) -> laravel::Result<()> {
        redis::default_connection()?
            .publish(&channel(owner_id).await?, self)
            .await?;

        Ok(())
    }

    /// The checks of `user`'s monitors from now on, and nobody else's. The subscription is in
    /// place when this returns, so nothing published afterwards is missed.
    pub async fn subscribe(user: &User) -> laravel::Result<impl Stream<Item = Self> + use<>> {
        let messages = redis::default_connection()?.subscribe(channel(user.id).await?).await?;

        Ok(messages.filter_map(async |message| {
            message
                .json()
                .inspect_err(|error| tracing::warn!(%error, "unreadable check update skipped"))
                .ok()
        }))
    }
}

/// Redis pub/sub channels are server-wide, not per Redis database, while user IDs are only unique
/// within one Postgres database. Naming the database keeps two apps sharing a Redis server (staging
/// and production, or parallel tests) from reading each other's users.
async fn channel(user_id: u64) -> laravel::Result<String> {
    let database = db::query!("SELECT current_database()")
        .scalar::<String>()
        .await?
        .unwrap_or_default();

    Ok(format!("{database}.monitors.user.{user_id}"))
}
