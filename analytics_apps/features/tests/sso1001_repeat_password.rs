#![cfg(feature = "postgres-integration")]

use analytics_features::evi::evi1001::api_router::ingestion::IngestState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use axum::body::Body;
use axum::body::to_bytes;
use axum::http::Request;
use axum::http::StatusCode;
use axum::http::header;
use std::sync::Arc;
use tower::ServiceExt;

fn app(pool: sqlx::PgPool) -> axum::Router {
    analytics_features::routes(IngestState {
        pool,
        tokens: Arc::new(IngestTokens {
            chat: "fixture-chat".into(),
            pet: "fixture-pet".into(),
        }),
    })
}
async fn request(
    app: axum::Router,
    method: &str,
    path: &str,
    form: Option<String>,
    cookie: Option<&str>,
) -> axum::response::Response {
    let mut builder = if method == "POST" {
        Request::post(path)
            .header(header::ORIGIN, "http://127.0.0.1:3100")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
    } else {
        Request::get(path)
    };
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    app.oneshot(
        builder
            .body(form.map_or_else(Body::empty, Body::from))
            .unwrap(),
    )
    .await
    .unwrap()
}
fn cookie(response: &axum::response::Response) -> String {
    response.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned()
}
async fn csrf(response: axum::response::Response) -> String {
    let html = String::from_utf8(
        to_bytes(response.into_body(), 16000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    html.split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .to_owned()
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_can_change_password_again_after_initialization(pool: sqlx::PgPool) {
    analytics_features::sso::sso1001::api_router::bootstrap::initialize(
        &pool,
        "lesson-first-password".into(),
    )
    .await
    .unwrap();
    let first = request(
        app(pool.clone()),
        "POST",
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-first-password".into()),
        None,
    )
    .await;
    assert_eq!(first.status(), StatusCode::SEE_OTHER);
    assert_eq!(first.headers()[header::LOCATION], "/sso/sso1002/index");
    let c1 = cookie(&first);
    let initial_page = request(
        app(pool.clone()),
        "GET",
        "/sso/sso1002/index",
        None,
        Some(&c1),
    )
    .await;
    assert_eq!(initial_page.status(), StatusCode::OK);
    let token1 = csrf(initial_page).await;
    let initial_form = format!(
        "current_password=lesson-first-password&new_password=lesson-second-password&confirm_password=lesson-second-password&email=first%40example.test&csrf={token1}"
    );
    let changed1 = request(
        app(pool.clone()),
        "POST",
        "/sso/sso1002/rat/update-password",
        Some(initial_form),
        Some(&c1),
    )
    .await;
    assert_eq!(changed1.status(), StatusCode::SEE_OTHER);

    let second_login = request(
        app(pool.clone()),
        "POST",
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-second-password".into()),
        None,
    )
    .await;
    assert_eq!(second_login.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        second_login.headers()[header::LOCATION],
        "/rpt/rpt1001/index"
    );
    let c2 = cookie(&second_login);
    // 有效工作階段應能開啟變更密碼表單，不應直接返回報表。
    let second_page = request(
        app(pool.clone()),
        "GET",
        "/sso/sso1002/index",
        None,
        Some(&c2),
    )
    .await;
    assert_eq!(second_page.status(), StatusCode::OK);
    let token2 = csrf(second_page).await;
    let next_form = format!(
        "current_password=lesson-second-password&new_password=lesson-third-password&confirm_password=lesson-third-password&email=second%40example.test&csrf={token2}"
    );
    let changed2 = request(
        app(pool.clone()),
        "POST",
        "/sso/sso1002/rat/update-password",
        Some(next_form),
        Some(&c2),
    )
    .await;
    assert_eq!(changed2.status(), StatusCode::SEE_OTHER);
    assert_eq!(changed2.headers()[header::LOCATION], "/sso/sso1001/index");
    let stored_email: String =
        sqlx::query_scalar("SELECT user_email FROM uac_user WHERE lower(user_acnt)='admin'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored_email, "second@example.test");
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_login_session")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0);
    assert_eq!(
        request(
            app(pool.clone()),
            "POST",
            "/sso/sso1001/rat/create-session",
            Some("username=admin&password=lesson-second-password".into()),
            None
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    // 測試資料先結束等待，再驗證正確密碼可登入。
    sqlx::query("UPDATE uac_login_attempt SET blocked_until='0'")
        .execute(&pool)
        .await
        .unwrap();
    let third = request(
        app(pool),
        "POST",
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-third-password".into()),
        None,
    )
    .await;
    assert_eq!(third.status(), StatusCode::SEE_OTHER);
    assert_eq!(third.headers()[header::LOCATION], "/rpt/rpt1001/index");
}
