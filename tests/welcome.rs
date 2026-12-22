use app::models::{StatusPage, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_introduction_with_the_demo_status_page(app: Application) -> laravel::Result<()> {
    create!(StatusPage::factory().public() { slug: "demo-sirket-durumu" }).await?;

    // Without `.etc()` nothing beyond these props is sent: no leftover framework version.
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome")
        .equals("demoStatusUrl", "/status/demo-sirket-durumu");

    Ok(())
}

#[laravel::test]
async fn the_demo_link_is_left_out_until_that_page_is_published(app: Application) -> laravel::Result<()> {
    app.get("/")
        .await
        .assert_inertia()
        .equals("demoStatusUrl", None::<String>);

    create!(StatusPage::factory() { slug: "demo-sirket-durumu" }).await?;
    app.get("/")
        .await
        .assert_inertia()
        .equals("demoStatusUrl", None::<String>);

    Ok(())
}

#[laravel::test]
async fn logged_in_users_go_straight_to_the_dashboard(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/").acting_as(&user).await.assert_redirect_to("/dashboard");

    Ok(())
}
