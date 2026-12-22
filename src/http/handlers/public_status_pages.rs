//! The status page visitors see, without logging in.

use laravel::cache;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{PublicStatusPage, StatusPage};

/// Takes the slug rather than a bound `StatusPage`: binding would query the database on every request,
/// and the point of the cache is that a busy public page doesn't.
pub async fn show(Params(slug): Params<String>) -> laravel::Result<Page> {
    if !StatusPage::is_valid_slug(&slug) {
        return Err(laravel::abort(404));
    }

    // A miss is an error, and `remember` stores no errors, so made-up slugs never fill the cache...
    let page = cache::remember(
        &StatusPage::cache_key(&slug),
        StatusPage::CACHE_SECONDS.seconds(),
        async || {
            PublicStatusPage::find(&slug, laravel::now().timestamp())
                .await?
                .ok_or_else(|| laravel::abort(404))
        },
    )
    .await?;

    Ok(inertia::render("status/Show", props! { page }))
}
