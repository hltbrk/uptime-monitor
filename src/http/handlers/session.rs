//! Login (`create`, `store`) and logout (`destroy`): a session is the resource being created and destroyed.

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("auth/Login", props! {})
}

pub async fn store(auth: Auth<User>, form: Valid<Login>) -> laravel::Result<Redirect> {
    // Keyed by email + client IP; counted before the password check, cleared on success.
    auth.attempt(&form.email, &form.password)
        .remember(form.remember)
        .throttle(Limit::per_minute(5))
        .await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
