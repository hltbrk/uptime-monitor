use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::User;

pub struct HandleInertiaRequests;

/// Only what the layout needs: the model's other columns never reach the browser.
#[derive(Serialize)]
struct AuthUser {
    id: u64,
    name: String,
    email: String,
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let user = user.map(|user| AuthUser {
            id: user.id,
            name: user.name,
            email: user.email,
        });

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => props! { user => user },
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        // With `clear_history` on logout, the back button can't restore pages seen while logged in.
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
