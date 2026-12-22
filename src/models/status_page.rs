use std::collections::HashMap;

use laravel::auth::{Access, policy};
use laravel::db::{self, col};
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, create, factory, join_row, joined, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{Monitor, MonitorStatus, Uptime, User};

/// A page anyone can open at `/status/{slug}`, listing monitors its owner picked.
#[model]
pub struct StatusPage {
    pub id: u64,
    pub user_id: u64,
    pub slug: String,
    pub title: String,
    #[default]
    pub is_public: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to_many]
    pub monitors: BelongsToMany<Monitor, StatusPageMonitor>,
}

/// The link between a page and a monitor. `user_id` repeats both owners: the table's composite
/// foreign keys reject a row whose page and monitor belong to different users.
#[join_row(table = "status_page_monitor")]
pub struct StatusPageMonitor {
    pub user_id: u64,
    pub position: i32,
}

impl StatusPage {
    pub const SLUG_MIN: usize = 3;
    pub const SLUG_MAX: usize = 64;

    /// How long a public page is served from the cache: one scheduler tick, the soonest anything
    /// on it can change.
    pub const CACHE_SECONDS: i64 = Monitor::TICK_SECONDS;

    /// Lowercase ASCII words joined by single dashes. The `status_pages_slug_format_check`
    /// constraint holds the same rule in the database.
    pub fn is_valid_slug(slug: &str) -> bool {
        (Self::SLUG_MIN..=Self::SLUG_MAX).contains(&slug.len())
            && slug.split('-').all(|word| {
                !word.is_empty()
                    && word
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            })
    }

    /// A free slug made from the title: `durum-sayfasi`, then `durum-sayfasi-2`, and so on.
    pub async fn unique_slug_from(title: &str) -> laravel::Result<String> {
        let mut base = title
            .ascii()
            .slug()
            .take(Self::SLUG_MAX - 4)
            .trim_end_matches('-')
            .to_string();
        if !Self::is_valid_slug(&base) {
            base = "durum".to_string();
        }

        let mut slug = base.clone();
        for suffix in 2.. {
            if !StatusPage::query().filter(StatusPage::slug.eq(&slug)).exists().await? {
                break;
            }
            slug = format!("{base}-{suffix}");
        }

        Ok(slug)
    }

    pub fn cache_key(slug: &str) -> String {
        format!("status-page:{slug}")
    }

    /// Monitor IDs on the page, in the order the page shows them.
    pub async fn monitor_ids(&self) -> laravel::Result<Vec<u64>> {
        db::table("status_page_monitor")
            .filter(col("status_page_id").eq(self.id))
            .order_by(col("position").asc())
            .pluck("monitor_id")
            .await
    }

    /// Replace the page's monitors with `monitor_ids`, shown in that order.
    pub async fn sync_monitors(&self, monitor_ids: &[u64]) -> laravel::Result<()> {
        let links: Vec<_> = monitor_ids
            .iter()
            .zip(0..)
            .map(|(&monitor_id, position)| {
                (
                    monitor_id,
                    joined!(StatusPageMonitor {
                        user_id: self.user_id,
                        position,
                    }),
                )
            })
            .collect();

        self.monitors().sync(links).await?;

        Ok(())
    }
}

/// What `/status/{slug}` shows. Built field by field so the URL, error messages, incident causes and
/// internal IDs never reach a visitor: this is also what the cache stores.
#[derive(Debug, Serialize, Deserialize)]
pub struct PublicStatusPage {
    pub title: String,
    pub monitors: Vec<PublicMonitor>,
    /// When this snapshot was taken; the page may be up to `CACHE_SECONDS` old.
    pub generated_at: Timestamp,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PublicMonitor {
    pub name: String,
    pub state: PublicState,
    /// Start of the open incident, if there is one.
    pub outage_since: Option<Timestamp>,
    /// One entry per UTC day, oldest first, today last.
    pub days: Vec<DailyUptime>,
}

/// A monitor's state as visitors see it. A paused monitor keeps its last `up`/`down`, which would be
/// stale, so it shows as paused instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicState {
    Pending,
    Up,
    Down,
    Paused,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct DailyUptime {
    pub date: Date,
    #[serde(flatten)]
    pub uptime: Uptime,
}

#[derive(db::FromRow)]
struct MonitorRow {
    monitor_id: u64,
    name: String,
    status: MonitorStatus,
    is_active: bool,
    outage_since: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct DayRow {
    monitor_id: u64,
    date: Date,
    checks: i64,
    ok: i64,
}

impl PublicStatusPage {
    /// Days of uptime bars, today included.
    pub const DAYS: i32 = 90;

    /// The public page at `slug`, or `None` when there is none or its owner hasn't published it.
    pub async fn find(slug: &str, now: Timestamp) -> laravel::Result<Option<Self>> {
        let page = StatusPage::query()
            .filter(StatusPage::slug.eq(slug))
            .filter(StatusPage::is_public.eq(true))
            .first()
            .await?;
        let Some(page) = page else {
            return Ok(None);
        };

        let page_id = page.id;
        let rows: Vec<MonitorRow> = db::query!(
            "SELECT p.monitor_id, m.name, m.status, m.is_active, i.started_at AS outage_since
             FROM status_page_monitor p
             JOIN monitors m ON m.id = p.monitor_id
             LEFT JOIN incidents i ON i.monitor_id = m.id AND i.resolved_at IS NULL
             WHERE p.status_page_id = {page_id}
             ORDER BY p.position"
        )
        .select_as()
        .await?;
        let mut days = Self::daily_uptime(page_id, now).await?;

        let monitors = rows
            .into_iter()
            .map(|row| PublicMonitor {
                state: match (row.is_active, row.status) {
                    (false, _) => PublicState::Paused,
                    (true, MonitorStatus::Pending) => PublicState::Pending,
                    (true, MonitorStatus::Up) => PublicState::Up,
                    (true, MonitorStatus::Down) => PublicState::Down,
                },
                days: days.remove(&row.monitor_id).unwrap_or_default(),
                name: row.name,
                outage_since: row.outage_since,
            })
            .collect();

        Ok(Some(Self {
            title: page.title,
            monitors,
            generated_at: now,
        }))
    }

    /// Every monitor on the page × the last `DAYS` UTC days. Summarised days come from `daily_uptime`;
    /// raw checks are read only after each monitor's newest summary, which once the daily prune runs
    /// is just today. Days without either are kept, so a bar shows "no data" instead of disappearing.
    async fn daily_uptime(page_id: u64, now: Timestamp) -> laravel::Result<HashMap<u64, Vec<DailyUptime>>> {
        let days_back = Self::DAYS - 1;

        let rows: Vec<DayRow> = db::query!(
            "WITH bounds AS (
                SELECT ({now} AT TIME ZONE 'UTC')::date - {days_back} AS first_day,
                       ({now} AT TIME ZONE 'UTC')::date AS today
            ),
            page AS (
                SELECT p.monitor_id,
                       (SELECT max(d.date) FROM daily_uptime d WHERE d.monitor_id = p.monitor_id) AS summarized_until
                FROM status_page_monitor p
                WHERE p.status_page_id = {page_id}
            ),
            counts AS (
                SELECT d.monitor_id, d.date, d.checks::bigint AS checks, d.ok::bigint AS ok
                FROM daily_uptime d
                JOIN page USING (monitor_id), bounds b
                WHERE d.date >= b.first_day
                UNION ALL
                SELECT c.monitor_id,
                       (c.checked_at AT TIME ZONE 'UTC')::date,
                       count(*),
                       count(*) FILTER (WHERE c.ok)
                FROM checks c
                JOIN page USING (monitor_id), bounds b
                WHERE c.checked_at >= greatest(b.first_day, page.summarized_until + 1)::timestamp AT TIME ZONE 'UTC'
                  AND c.checked_at <= {now}
                GROUP BY 1, 2
            )
            SELECT p.monitor_id,
                   series.day::date AS date,
                   coalesce(counts.checks, 0) AS checks,
                   coalesce(counts.ok, 0) AS ok
            FROM status_page_monitor p
            CROSS JOIN bounds b
            CROSS JOIN LATERAL generate_series(b.first_day, b.today, interval '1 day') AS series(day)
            LEFT JOIN counts ON counts.monitor_id = p.monitor_id AND counts.date = series.day::date
            WHERE p.status_page_id = {page_id}
            ORDER BY p.monitor_id, series.day"
        )
        .select_as()
        .await?;

        let mut days: HashMap<u64, Vec<DailyUptime>> = HashMap::new();
        for row in rows {
            days.entry(row.monitor_id).or_default().push(DailyUptime {
                date: row.date,
                uptime: Uptime::new(row.checks, row.ok),
            });
        }

        Ok(days)
    }
}

pub struct StatusPagePolicy;

#[policy]
impl StatusPagePolicy {
    pub fn update(user: &User, page: &StatusPage) -> Access {
        Self::owner_only(user, page)
    }

    pub fn delete(user: &User, page: &StatusPage) -> Access {
        Self::owner_only(user, page)
    }
}

impl StatusPagePolicy {
    // 404 like MonitorPolicy: the management IDs are sequential, a 403 would confirm which exist...
    fn owner_only(user: &User, page: &StatusPage) -> Access {
        if user.id == page.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(StatusPage)]
pub struct StatusPageFactory;

impl StatusPageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<StatusPage> {
        create!(StatusPage {
            user: User::factory(),
            slug: fake.unique().slug(),
            title: fake.company(),
        })
    }

    pub fn public(self) -> Self {
        self.state(|page, _| page.is_public(true))
    }
}
