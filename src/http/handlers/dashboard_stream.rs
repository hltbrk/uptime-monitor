use laravel::auth::Authenticated;
use laravel::http::Json;
use laravel::http::sse::{Event, EventStream};
use laravel::stream::{self, StreamExt};

use crate::events::CheckCompleted;
use crate::models::User;

/// The signed-in user's check results as server-sent events. The first event, `subscribed`, says the
/// subscription is in place: a page that reloads its data then has missed nothing in between. Its data
/// isn't empty because browsers drop events without data.
///
/// A guest gets a plain 401, not `Authenticate`'s redirect: EventSource would follow it to the login
/// page and fail without saying why, so the page could only keep retrying.
pub async fn show(user: Option<Authenticated<User>>) -> laravel::Result<EventStream> {
    let Some(Authenticated(user)) = user else {
        return Err(laravel::abort(401));
    };
    let updates = CheckCompleted::subscribe(&user).await?;

    Ok(EventStream::new(
        stream::once(async { Event::new("subscribed", "ready") })
            .chain(updates.map(|update| Event::from(Json(update)))),
    ))
}
