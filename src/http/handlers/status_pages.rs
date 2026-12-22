//! Managing a user's status pages. Visitors see them through `public_status_pages`.

use laravel::cache;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, ValidationRule, invalid};
use serde::Serialize;

use crate::models::{Monitor, StatusPage, StatusPagePolicy, User};

/// Matches the `max_items(50)` rules below.
pub const MAX_MONITORS: usize = 50;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreStatusPage {
    #[validate(required, max_length(255))]
    pub title: String,
    /// Made from the title when left blank.
    #[transform(lowercase)]
    #[validate(ValidSlug, unique(StatusPage::slug))]
    pub slug: Option<String>,
    #[serde(default)]
    pub is_public: bool,
    #[serde(default)]
    #[validate(bail, max_items(50), distinct)]
    pub monitor_ids: Vec<u64>,
}

/// Only the owner may submit it: a stranger gets the policy's 404 before validation runs.
#[laravel::input]
#[validate(authorize(StatusPagePolicy::update, route))]
pub struct UpdateStatusPage {
    #[validate(required, max_length(255))]
    pub title: String,
    #[transform(lowercase)]
    #[validate(required, ValidSlug, unique(StatusPage::slug, ignore = route))]
    pub slug: String,
    #[serde(default)]
    pub is_public: bool,
    #[serde(default)]
    #[validate(bail, max_items(50), distinct)]
    pub monitor_ids: Vec<u64>,
}

#[derive(Serialize)]
pub struct StatusPageRow {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub is_public: bool,
    pub monitors: u64,
}

/// A monitor as the page form offers it: the URL helps the owner tell monitors apart.
#[derive(Serialize)]
pub struct MonitorChoice {
    pub id: u64,
    pub name: String,
    pub url: String,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let pages: Vec<StatusPageRow> = StatusPage::query()
        .filter(StatusPage::user_id.eq(user.id))
        .with_count(StatusPage::monitors)
        .order_by(StatusPage::title)
        .order_by(StatusPage::id)
        .get()
        .await?
        .into_iter()
        .map(|page| StatusPageRow {
            monitors: page.monitors.count(),
            id: page.id,
            slug: page.slug,
            title: page.title,
            is_public: page.is_public,
        })
        .collect();

    Ok(inertia::render("status-pages/Index", props! { pages }))
}

pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let monitors = monitor_choices(&user).await?;

    Ok(inertia::render("status-pages/Create", props! { monitors }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreStatusPage>,
) -> laravel::Result<Redirect> {
    ensure_owned(&user, &form.monitor_ids).await?;

    db::transaction(async |_| {
        let slug = match form.slug {
            Some(slug) => slug,
            None => StatusPage::unique_slug_from(&form.title).await?,
        };
        let page = create!(StatusPage {
            user: &user,
            slug,
            title: form.title,
            is_public: form.is_public,
        })
        .await?;
        page.sync_monitors(&form.monitor_ids).await
    })
    .await?;

    Ok(redirect!(index))
}

pub async fn edit(user: Authenticated<User>, page: StatusPage) -> laravel::Result<Page> {
    user.authorize(StatusPagePolicy::update, &page).await?;
    let monitors = monitor_choices(&user).await?;
    let monitor_ids = page.monitor_ids().await?;

    Ok(inertia::render(
        "status-pages/Edit",
        props! { page, monitors, monitor_ids },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut page: StatusPage,
    Valid(form): Valid<UpdateStatusPage>,
) -> laravel::Result<Redirect> {
    ensure_owned(&user, &form.monitor_ids).await?;
    let old_slug = page.slug.clone();

    db::transaction(async |_| {
        update!(page {
            title: form.title,
            slug: form.slug,
            is_public: form.is_public,
        })
        .await?;
        page.sync_monitors(&form.monitor_ids).await
    })
    .await?;

    // Unpublishing or renaming takes effect now, not when the cached copy expires.
    cache::forget(&StatusPage::cache_key(&old_slug)).await?;

    Ok(redirect!(index))
}

pub async fn destroy(user: Authenticated<User>, page: StatusPage) -> laravel::Result<Redirect> {
    user.authorize(StatusPagePolicy::delete, &page).await?;

    let key = StatusPage::cache_key(&page.slug);
    page.delete().await?;
    cache::forget(&key).await?;

    Ok(redirect!(index))
}

async fn monitor_choices(user: &User) -> laravel::Result<Vec<MonitorChoice>> {
    let monitors = Monitor::query()
        .filter(Monitor::user_id.eq(user.id))
        .order_by(Monitor::name)
        .order_by(Monitor::id)
        .get()
        .await?;

    Ok(monitors
        .into_iter()
        .map(|monitor| MonitorChoice {
            id: monitor.id,
            name: monitor.name,
            url: monitor.url,
        })
        .collect())
}

/// Every picked monitor must be the user's own, checked in one query. The join table's composite
/// foreign keys hold the same rule in the database; this turns a violation into a form error.
async fn ensure_owned(user: &User, monitor_ids: &[u64]) -> laravel::Result<()> {
    if monitor_ids.is_empty() {
        return Ok(());
    }

    let owned = Monitor::query()
        .filter(Monitor::user_id.eq(user.id))
        .filter(Monitor::id.is_in(monitor_ids.iter().copied()))
        .count()
        .await?;
    if owned != monitor_ids.len() as u64 {
        invalid!(monitor_ids => "Yalnızca kendi monitörlerinizi ekleyebilirsiniz.");
    }

    Ok(())
}

/// Same rule as `StatusPage::is_valid_slug` and the database's `status_pages_slug_format_check`.
struct ValidSlug;

impl ValidationRule for ValidSlug {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value else {
            return Ok(());
        };

        match value.deserialize::<String>() {
            Ok(slug) if StatusPage::is_valid_slug(&slug) => Ok(()),
            _ => Err(field.reject(format!(
                "Adres {}-{} karakter olmalı; yalnızca küçük harf (a-z), rakam ve aralarda tek tire içerebilir.",
                StatusPage::SLUG_MIN,
                StatusPage::SLUG_MAX
            ))),
        }
    }
}
