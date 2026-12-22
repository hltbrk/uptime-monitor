use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{RoundMode, Span, Timestamp, TimestampRound, Unit};
use serde::{Deserialize, Serialize};

use crate::models::{Check, Incident, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Head,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MonitorStatus {
    /// Not checked yet.
    Pending,
    Up,
    Down,
}

#[model]
pub struct Monitor {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    pub url: String,
    #[default]
    pub method: HttpMethod,
    #[default]
    pub interval_seconds: i32,
    #[default]
    pub timeout_ms: i32,
    #[default]
    pub expected_status: i32,
    #[default]
    pub is_active: bool,
    #[default]
    pub status: MonitorStatus,
    pub last_checked_at: Option<Timestamp>,
    pub next_check_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub checks: HasMany<Check>,
    #[has_one(latest_of_many = Check::checked_at)]
    pub latest_check: HasOne<Option<Check>>,
    #[has_many]
    pub incidents: HasMany<Incident>,
}

impl Monitor {
    /// Allowed check intervals in seconds: multiples of the 30 s scheduler tick (AGENTS 2.1).
    /// The `monitors_interval_seconds_check` constraint enforces the same list in the database.
    pub const INTERVALS: [i32; 5] = [30, 60, 120, 300, 600];

    /// The HTTP timeout's hard cap; the job's own timeout (45 s) is chosen to outlast it.
    pub const MAX_TIMEOUT_MS: i32 = 30_000;

    /// Room left inside every interval after the longest request, for the queue wait and the
    /// database write, so a check always finishes before the next one is due (AGENTS 2.1).
    /// The `monitors_timeout_fits_interval_check` constraint enforces the same formula.
    pub const TIMEOUT_MARGIN_MS: i32 = 5_000;

    pub fn max_timeout_ms(interval_seconds: i32) -> i32 {
        (interval_seconds * 1000 - Self::TIMEOUT_MARGIN_MS).min(Self::MAX_TIMEOUT_MS)
    }

    /// Whether both describe the same measurement. When they don't, an old `up`/`down` says
    /// nothing about the new settings, so comparing the two would invent a transition.
    pub fn measures_like(&self, other: &Monitor) -> bool {
        self.url == other.url
            && self.method == other.method
            && self.expected_status == other.expected_status
            && self.timeout_ms == other.timeout_ms
    }

    /// The scheduler's tick in seconds; every interval is a multiple of it.
    pub const TICK_SECONDS: i64 = 30;

    /// The tick a scheduler run at `now` serves: times on the 30 s grid since the Unix epoch, which
    /// is where `schedule:run` fires (each minute and half past it). Rounding to the nearest one
    /// keeps a run that fires a moment early on the right tick.
    pub fn current_tick(now: Timestamp) -> Timestamp {
        Self::tick_round(now, RoundMode::HalfExpand)
    }

    /// The tick window `time` falls in.
    pub fn tick_start(time: Timestamp) -> Timestamp {
        Self::tick_round(time, RoundMode::Floor)
    }

    /// Due times before this belong to `tick`.
    pub fn due_before(tick: Timestamp) -> Timestamp {
        tick + Self::TICK_SECONDS.seconds()
    }

    /// Whether `tick` should check this monitor: its due time falls in the tick's window.
    pub fn is_due(&self, tick: Timestamp) -> bool {
        self.next_check_at < Self::due_before(tick)
    }

    /// Advance from the planned time, not the finish time, so neither a slow check nor the
    /// worker's delay drifts the schedule; once the planned time is no later than the tick that
    /// ran this check, start again from that tick, without backfilling. Due times stay on the
    /// tick grid, so the tick they name checks them...
    pub fn next_check_after(&self, tick: Timestamp) -> Timestamp {
        let planned = Self::tick_start(self.next_check_at) + self.interval();

        if planned > tick {
            planned
        } else {
            tick + self.interval()
        }
    }

    pub fn interval(&self) -> Span {
        i64::from(self.interval_seconds).seconds()
    }

    fn tick_round(time: Timestamp, mode: RoundMode) -> Timestamp {
        let options = TimestampRound::new()
            .smallest(Unit::Second)
            .increment(Self::TICK_SECONDS)
            .mode(mode);

        time.round(options)
            .expect("30 s divides a day, so any timestamp rounds to it")
    }
}

pub struct MonitorPolicy;

#[policy]
impl MonitorPolicy {
    pub fn view(user: &User, monitor: &Monitor) -> Access {
        Self::owner_only(user, monitor)
    }

    pub fn update(user: &User, monitor: &Monitor) -> Access {
        Self::owner_only(user, monitor)
    }

    pub fn delete(user: &User, monitor: &Monitor) -> Access {
        Self::owner_only(user, monitor)
    }
}

impl MonitorPolicy {
    // 404 rather than 403: monitor IDs are sequential, so a 403 would confirm which ones exist...
    fn owner_only(user: &User, monitor: &Monitor) -> Access {
        if user.id == monitor.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Monitor)]
pub struct MonitorFactory;

impl MonitorFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Monitor> {
        create!(Monitor {
            user: User::factory(),
            name: fake.company(),
            url: fake.url(),
            next_check_at: laravel::now(),
        })
    }

    pub fn every(self, seconds: i32) -> Self {
        self.state(move |monitor, _| monitor.interval_seconds(seconds))
    }

    pub fn paused(self) -> Self {
        self.state(|monitor, _| monitor.is_active(false))
    }

    pub fn down(self) -> Self {
        self.state(|monitor, _| monitor.status(MonitorStatus::Down))
    }
}
