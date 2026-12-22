use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::User;

async fn find_user(email: &str) -> laravel::Result<Option<User>> {
    User::query().filter(User::email.eq(email)).first().await
}

#[laravel::test]
async fn a_visitor_can_register_and_is_logged_in(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("name", "Ada"),
            ("email", "Ada@Example.com"),
            ("password", "correct-horse"),
            ("password_confirmation", "correct-horse"),
        ])
        .await;

    let user = find_user("ada@example.com")
        .await?
        .expect("the email is stored lowercased");

    response.assert_redirect_to("/dashboard").assert_authenticated_as(&user);
    assert!(
        laravel::hash::check("correct-horse", &user.password).await,
        "the password is stored as a bcrypt hash"
    );

    Ok(())
}

#[laravel::test]
async fn registration_validates_its_input(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "taken@example.com" }).await?;

    app.post("/register")
        .from("/register")
        .form([
            ("name", "Ada"),
            ("email", "TAKEN@example.com"),
            ("password", "short"),
            ("password_confirmation", "different"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email", "password"])
        .assert_valid(&["name"])
        .assert_session_missing_input("password")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_registered_user_can_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;
    let email = user.email.to_uppercase();

    let response = app
        .post("/login")
        .form([("email", email.as_str()), ("password", "password")])
        .await;

    response.assert_redirect_to("/dashboard").assert_authenticated_as(&user);

    app.get("/dashboard").with_cookies_from(&response).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_is_throttled_after_five_failed_attempts(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_invalid_messages(&[("email", "do not match our records")]);
    }

    // Even the right password is refused until the bucket refills.
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid_messages(&[("email", "Too many login attempts")])
        .assert_guest();

    // One attempt comes back every 12 seconds.
    app.travel(13.seconds());

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
    app.post("/logout").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn logged_in_users_skip_the_guest_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/login")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");
    app.get("/register")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn a_user_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn the_dashboard_shares_only_a_user_summary(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("auth.user.id", user.id)
        .equals("auth.user.email", user.email.as_str())
        .missing("auth.user.password")
        .missing("auth.user.remember_token");

    Ok(())
}

#[laravel::test]
async fn the_auth_pages_render(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Login");
    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Register");
}
