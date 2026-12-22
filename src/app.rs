use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::proxies::Proxies;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, config| {
            // A wrong entry stops the application at start: trusting nothing instead would quietly
            // turn every rate limit into one shared bucket. An empty list must not reach the call:
            // that would trust no proxy, overriding Laravel Cloud's default of trusting its own.
            let trusted = &config.section::<Proxies>().trusted;
            if !trusted.is_empty()
                && let Err(error) = middleware.try_trust_proxies(trusted)
            {
                panic!("TRUSTED_PROXIES: {error}");
            }
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
