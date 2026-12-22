use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::routing::{Action, resource};

use crate::http::handlers::{
    dashboard, dashboard_stream, monitors, public_status_pages, registration, session, status_pages, welcome,
};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/", welcome::show);
        route.get("/login", session::create);
        route.post("/login", session::store);
        route.get("/register", registration::create);
        route.post("/register", registration::store);
    });

    // Public and uncached misses still reach the database, so each visitor gets its own budget.
    route
        .get("/status/{slug}", public_status_pages::show)
        .middleware(Throttle::per_minute(60).bucket("status-page"));

    // Outside `Authenticate`, which redirects guests: the stream answers them with 401 itself.
    // Per user. A dropped stream retries every 5 s plus one probe, about 24 a minute per tab...
    route
        .get("/dashboard/stream", dashboard_stream::show)
        .middleware(Throttle::per_minute(60).bucket("dashboard-stream"));

    route.middleware(Authenticate).group(|route| {
        route.get("/dashboard", dashboard::show);
        // Each monitor makes our server send a request every 30 s, so creating them is rationed...
        route
            .post("/monitors", monitors::store)
            .middleware(Throttle::per_minute(10).bucket("monitor-create"));
        resource!(monitors).except([Action::Index, Action::Store]);
        resource!(status_pages);
        route.post("/logout", session::destroy);
    });

    route.fallback(async || laravel::abort(404));
}
