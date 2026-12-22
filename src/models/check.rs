use std::collections::HashMap;

use laravel::db;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{RoundMode, Timestamp, TimestampRound, Unit};
use serde::{Deserialize, Serialize};

use crate::models::Monitor;

/// One HTTP check of a monitor. Written once by the worker, never updated.
#[model]
pub struct Check {
    pub id: u64,
    pub monitor_id: u64,
    /// `None` when no response arrived (timeout, connection error).
    pub status_code: Option<i32>,
    pub response_ms: Option<i32>,
    pub ok: bool,
    pub error: Option<String>,
    pub checked_at: Timestamp,

    #[belongs_to]
    pub monitor: BelongsTo<Monitor>,
}

/// One slice of the response-time chart. Times are those of healthy responses only: an error page
/// or a timeout measures something else, so failures are counted instead of averaged in.
#[derive(Debug, Serialize, db::FromRow)]
pub struct ResponseBucket {
    pub starts_at: Timestamp,
    pub checks: i64,
    pub failures: i64,
    /// `None` when the bucket has no healthy response: no checks at all, or only failures.
    pub avg_ms: Option<i32>,
    pub max_ms: Option<i32>,
}

/// Uptime over one window: the share of checks that passed.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Uptime {
    pub checks: i64,
    pub ok: i64,
    /// `None` without checks: "no data" is not 0 % or 100 %.
    pub percent: Option<f64>,
}

#[derive(Serialize)]
pub struct UptimeSummary {
    pub day: Uptime,
    pub week: Uptime,
}

/// A monitor's last 24 hours as the dashboard shows it: the same window and rounding as
/// [`Check::uptime`]'s `day`, and the average over healthy responses like the chart's.
#[derive(Debug, PartialEq, Serialize)]
pub struct DaySummary {
    pub uptime: Uptime,
    pub avg_ms: Option<i32>,
}

#[derive(db::FromRow)]
struct DaySummaryRow {
    monitor_id: u64,
    checks: i64,
    ok: i64,
    avg_ms: Option<i32>,
}

#[derive(db::FromRow)]
struct UptimeCounts {
    day_checks: i64,
    day_ok: i64,
    week_checks: i64,
    week_ok: i64,
}

/// What one retention run did.
#[derive(Debug, PartialEq, Eq)]
pub struct Pruned {
    pub days_summarized: u64,
    pub checks_deleted: u64,
}

impl Check {
    /// Days of raw checks kept besides today. Everything that reads raw checks looks back at most
    /// 7 days (detail page) or 24 hours (dashboard, chart); the status page's older days come from
    /// `daily_uptime`.
    pub const RETENTION_DAYS: i32 = 30;

    pub const BUCKET_MINUTES: i32 = 5;

    /// Buckets in the chart: 24 hours of 5 minute buckets, the last one still filling.
    pub const BUCKETS: i32 = 24 * 60 / Self::BUCKET_MINUTES;

    /// The last 24 hours of `monitor_id` in clock-aligned buckets, oldest first, one row per bucket
    /// even when it has no checks, so the chart shows a gap instead of joining across one.
    /// Postgres aggregates: at a 30 s interval that is 2,880 rows reduced to 288.
    pub async fn response_buckets(monitor_id: u64, now: Timestamp) -> laravel::Result<Vec<ResponseBucket>> {
        let minutes = Self::BUCKET_MINUTES;
        let last = Self::bucket_start(now);
        let first = last - i64::from((Self::BUCKETS - 1) * minutes).minutes();

        db::query!(
            "WITH buckets AS (
                SELECT date_bin(make_interval(mins => {minutes}), checked_at, {first}) AS starts_at,
                       count(*) AS checks,
                       count(*) FILTER (WHERE NOT ok) AS failures,
                       round(avg(response_ms) FILTER (WHERE ok))::integer AS avg_ms,
                       max(response_ms) FILTER (WHERE ok) AS max_ms
                FROM checks
                WHERE monitor_id = {monitor_id} AND checked_at >= {first} AND checked_at <= {now}
                GROUP BY 1
            )
            SELECT series.starts_at,
                   coalesce(buckets.checks, 0) AS checks,
                   coalesce(buckets.failures, 0) AS failures,
                   buckets.avg_ms,
                   buckets.max_ms
            FROM generate_series({first}::timestamptz, {last}::timestamptz, make_interval(mins => {minutes}))
                AS series(starts_at)
            LEFT JOIN buckets USING (starts_at)
            ORDER BY series.starts_at"
        )
        .select_as()
        .await
    }

    /// Uptime over the 24 hours and the 7 days before `now`, in one pass over the index.
    pub async fn uptime(monitor_id: u64, now: Timestamp) -> laravel::Result<UptimeSummary> {
        let day_ago = now - 24.hours();
        let week_ago = now - (7 * 24).hours();

        let counts: UptimeCounts = db::query!(
            "SELECT count(*) FILTER (WHERE checked_at > {day_ago}) AS day_checks,
                    count(*) FILTER (WHERE ok AND checked_at > {day_ago}) AS day_ok,
                    count(*) AS week_checks,
                    count(*) FILTER (WHERE ok) AS week_ok
             FROM checks
             WHERE monitor_id = {monitor_id} AND checked_at > {week_ago} AND checked_at <= {now}"
        )
        .select_one_as()
        .await?
        .expect("an aggregate without GROUP BY returns one row");

        Ok(UptimeSummary {
            day: Uptime::new(counts.day_checks, counts.day_ok),
            week: Uptime::new(counts.week_checks, counts.week_ok),
        })
    }

    /// The last 24 hours of every monitor `user_id` owns, keyed by monitor ID, in one query however
    /// many monitors there are. A monitor without checks in the window is there too, with no data.
    pub async fn day_summaries(user_id: u64, now: Timestamp) -> laravel::Result<HashMap<u64, DaySummary>> {
        let day_ago = now - 24.hours();

        let rows: Vec<DaySummaryRow> = db::query!(
            "SELECT m.id AS monitor_id,
                    count(c.id) AS checks,
                    count(c.id) FILTER (WHERE c.ok) AS ok,
                    round(avg(c.response_ms) FILTER (WHERE c.ok))::integer AS avg_ms
             FROM monitors m
             LEFT JOIN checks c ON c.monitor_id = m.id AND c.checked_at > {day_ago} AND c.checked_at <= {now}
             WHERE m.user_id = {user_id}
             GROUP BY m.id"
        )
        .select_as()
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| {
                let summary = DaySummary {
                    uptime: Uptime::new(row.checks, row.ok),
                    avg_ms: row.avg_ms,
                };
                (row.monitor_id, summary)
            })
            .collect())
    }

    /// Summarise every finished UTC day not yet in `daily_uptime`, then delete raw checks older than
    /// `RETENTION_DAYS`, but only from days that have their summary. Safe to run again: a second
    /// run finds nothing new to summarise or delete. Run it inside a transaction.
    pub async fn summarize_and_prune(now: Timestamp) -> laravel::Result<Pruned> {
        let retention = Self::RETENTION_DAYS;

        // From the day after the newest summary, so a daily run reads one day, not 30...
        let days_summarized = db::query!(
            "INSERT INTO daily_uptime (monitor_id, date, checks, ok)
             SELECT monitor_id, (checked_at AT TIME ZONE 'UTC')::date, count(*), count(*) FILTER (WHERE ok)
             FROM checks
             WHERE checked_at < ({now} AT TIME ZONE 'UTC')::date::timestamp AT TIME ZONE 'UTC'
               AND checked_at >= coalesce((SELECT max(date) + 1 FROM daily_uptime), '-infinity'::date)::timestamp
                                 AT TIME ZONE 'UTC'
             GROUP BY 1, 2
             ON CONFLICT (monitor_id, date) DO UPDATE SET checks = EXCLUDED.checks, ok = EXCLUDED.ok"
        )
        .statement()
        .await?
        .rows_affected();

        let checks_deleted = db::query!(
            "DELETE FROM checks c
             WHERE c.checked_at < (({now} AT TIME ZONE 'UTC')::date - {retention})::timestamp AT TIME ZONE 'UTC'
               AND EXISTS (
                   SELECT 1 FROM daily_uptime d
                   WHERE d.monitor_id = c.monitor_id AND d.date = (c.checked_at AT TIME ZONE 'UTC')::date
               )"
        )
        .delete()
        .await?;

        Ok(Pruned {
            days_summarized,
            checks_deleted,
        })
    }

    fn bucket_start(time: Timestamp) -> Timestamp {
        let options = TimestampRound::new()
            .smallest(Unit::Minute)
            .increment(i64::from(Self::BUCKET_MINUTES))
            .mode(RoundMode::Floor);

        time.round(options)
            .expect("5 minutes divides a day, so any timestamp rounds to it")
    }
}

// The detail page's 7 day uptime must never lose checks to pruning...
const _: () = assert!(Check::RETENTION_DAYS > 7);

impl Uptime {
    /// Rounded down to two decimals, so one failed check in thousands never shows as 100 %.
    pub fn new(checks: i64, ok: i64) -> Self {
        let percent = (checks > 0).then(|| (ok * 10_000 / checks) as f64 / 100.0);

        Self { checks, ok, percent }
    }
}

#[factory(Check)]
pub struct CheckFactory;

impl CheckFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Check> {
        create!(Check {
            monitor: Monitor::factory(),
            status_code: 200,
            response_ms: fake.number(40..=800),
            ok: true,
            checked_at: laravel::now(),
        })
    }

    pub fn failed(self) -> Self {
        self.state(|check, _| check.status_code(500).ok(false).error("HTTP 500"))
    }

    pub fn timed_out(self) -> Self {
        self.state(|check, _| {
            check
                .status_code(None::<i32>)
                .response_ms(None::<i32>)
                .ok(false)
                .error("timeout")
        })
    }
}
