//! The introduction guests see at `/`. Logged-in users never reach it: the route redirects them.

use laravel::inertia::{self, Page, props};

use crate::models::StatusPage;

const DEMO_STATUS_PAGE: &str = "demo-sirket-durumu";

pub async fn show() -> laravel::Result<Page> {
    // A fresh deployment has no such page yet; a link to a 404 would be the first thing guests click.
    let demo_published = StatusPage::query()
        .filter(StatusPage::slug.eq(DEMO_STATUS_PAGE))
        .filter(StatusPage::is_public.eq(true))
        .exists()
        .await?;
    let demo_status_url = demo_published.then(|| format!("/status/{DEMO_STATUS_PAGE}"));

    Ok(inertia::render("Welcome", props! { demoStatusUrl => demo_status_url }))
}
