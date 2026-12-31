#![cfg(feature = "postgres-integration")]
mod support;

use analytics_features::sso::sso1001::api_router::bootstrap;
use axum::http::StatusCode;
use axum::http::header;
use support::http::body_text;
use support::http::get;
use support::http::post_form as post;
use support::http::response_cookie;

fn app(pool: sqlx::PgPool) -> axum::Router {
    support::app(pool, "test-chat", "test-pet")
}

#[sqlx::test(migrations = "./migrations")]
async fn rpt1001_integration_001_authorized_source_queries_preserve_access_boundaries(
    pool: sqlx::PgPool,
) {
    bootstrap::initialize(&pool, "first-password-rpt1001".into())
        .await
        .unwrap();
    for (source, event_type) in [
        ("web_chat", "chat.message.persisted"),
        ("desktop_pet", "pet.cleanup.succeeded"),
        ("desktop_pet", "pet.sleep.started"),
    ] {
        sqlx::query(
            "INSERT INTO product_events(source_app,event_id,schema_version,event_type)
             VALUES($1,$2,1,$3)",
        )
        .bind(source)
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(event_type)
        .execute(&pool)
        .await
        .unwrap();
    }
    let denied = get(
        app(pool.clone()),
        "/rpt/rpt1001/index?source=desktop_pet",
        None,
    )
    .await;
    assert_eq!(denied.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        denied.headers()[header::LOCATION],
        "/sso/sso1001/index?next=%2Frpt%2Frpt1001%2Findex%3Fsource%3Ddesktop_pet"
    );

    let initial = post(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        "username=admin&password=first-password-rpt1001".into(),
        None,
    )
    .await;
    assert_eq!(initial.status(), StatusCode::SEE_OTHER);
    let first_cookie = response_cookie(&initial);
    let restricted = get(
        app(pool.clone()),
        "/rpt/rpt1001/index?source=desktop_pet",
        Some(&first_cookie),
    )
    .await;
    assert_eq!(restricted.status(), StatusCode::SEE_OTHER);
    assert_eq!(restricted.headers()[header::LOCATION], "/sso/sso1002/index");

    let change = get(app(pool.clone()), "/sso/sso1002/index", Some(&first_cookie)).await;
    assert_eq!(change.status(), StatusCode::OK);
    let html = body_text(change).await;
    let csrf = html
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let changed=post(app(pool.clone()),"/sso/sso1002/rat/update-password",
        format!("current_password=first-password-rpt1001&new_password=next-password-rpt1001&confirm_password=next-password-rpt1001&email=rpt1001%40example.test&csrf={csrf}"),
        Some(&first_cookie)).await;
    assert_eq!(changed.status(), StatusCode::SEE_OTHER);

    let login = post(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        "username=admin&password=next-password-rpt1001".into(),
        None,
    )
    .await;
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    assert_eq!(login.headers()[header::LOCATION], "/rpt/rpt1001/index");
    let cookie = response_cookie(&login);

    let chat = get(app(pool.clone()), "/rpt/rpt1001/index", Some(&cookie)).await;
    assert_eq!(chat.status(), StatusCode::OK);
    let chat_html = body_text(chat).await;
    assert!(chat_html.contains("全部事件類型：1 筆已提交事件"));

    let pet = get(
        app(pool.clone()),
        "/rpt/rpt1001/index?source=desktop_pet",
        Some(&cookie),
    )
    .await;
    assert_eq!(pet.status(), StatusCode::OK);
    let pet_html = body_text(pet).await;
    assert!(pet_html.contains("全部事件類型：2 筆已提交事件"));
    assert!(!pet_html.contains("切換報表來源"));

    let forbidden = get(
        app(pool),
        "/rpt/rpt1001/index?source=unknown",
        Some(&cookie),
    )
    .await;
    assert_eq!(forbidden.status(), StatusCode::BAD_REQUEST);
}
