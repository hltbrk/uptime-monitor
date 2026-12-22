use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::{Check, Monitor, User};

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let monitors = Monitor::query()
        .filter(Monitor::user_id.eq(user.id))
        .with(Monitor::latest_check)
        .order_by(Monitor::name)
        .order_by(Monitor::id)
        .get()
        .await?;
    let user_id = user.id;

    // Lazy, so the live stream's reload of `monitors` doesn't recompute it...
    Ok(inertia::render(
        "Dashboard",
        props! {
            monitors,
            summaries => inertia::lazy(async move || Check::day_summaries(user_id, laravel::now().timestamp()).await),
        },
    ))
}
