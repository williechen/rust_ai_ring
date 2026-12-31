#![cfg(feature = "postgres-integration")]
mod support;
use analytics_features::evi::evi1001::api_router::ingestion::IngestState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use analytics_features::sso::sso1001::api_router::bootstrap;
use axum::http::StatusCode;
use axum::http::header;
use std::sync::Arc;
use support::http::body_text;
use support::http::response_cookie;
use support::http::send;

fn csrf(html: &str, action: &str) -> String {
    html.split(&format!("action=\"{action}\""))
        .nth(1)
        .unwrap()
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .into()
}

#[sqlx::test(migrations = "./migrations")]
async fn disabling_viewer_revokes_live_sessions_and_writes_audit(pool: sqlx::PgPool) {
    let admin = bootstrap::initialize(&pool, "lesson-password".into())
        .await
        .unwrap();
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&admin)
        .execute(&pool)
        .await
        .unwrap();
    let app = analytics_features::routes(IngestState {
        pool: pool.clone(),
        tokens: Arc::new(IngestTokens {
            chat: "chat-fixture".into(),
            pet: "pet-fixture".into(),
        }),
    });
    let login = send(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-password"),
        None,
    )
    .await;
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    let admin_cookie = response_cookie(&login);
    let page =
        body_text(send(app.clone(), "/usr/usr1001/index", None, Some(&admin_cookie)).await).await;
    let create_token = csrf(&page, "/usr/usr1001/rat/create-account");
    let form = format!(
        "username=reader46&password=reader-password&email=reader46%40example.test&chat=on&csrf={create_token}"
    );
    assert_eq!(
        send(
            app.clone(),
            "/usr/usr1001/rat/create-account",
            Some(&form),
            Some(&admin_cookie)
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    let id: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='reader46'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let reader_login = send(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        Some("username=reader46&password=reader-password"),
        None,
    )
    .await;
    assert_eq!(reader_login.status(), StatusCode::SEE_OTHER);
    let reader_cookie = response_cookie(&reader_login);
    let action = format!("/usr/usr1001/rat/update-account-status/{id}");
    let page =
        body_text(send(app.clone(), "/usr/usr1001/index", None, Some(&admin_cookie)).await).await;
    let token = csrf(&page, &action);
    assert_eq!(
        send(
            app.clone(),
            &action,
            Some("csrf=wrong"),
            Some(&admin_cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let status: String = sqlx::query_scalar("SELECT user_status FROM uac_user WHERE id=$1")
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "active");
    let response = send(
        app.clone(),
        &action,
        Some(&format!("csrf={token}")),
        Some(&admin_cookie),
    )
    .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        response.headers()[header::LOCATION],
        "/usr/usr1001/index?disabled=1"
    );
    let status: String = sqlx::query_scalar("SELECT user_status FROM uac_user WHERE id=$1")
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "disabled");
    let sessions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM uac_login_session WHERE user_id=$1")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(sessions, 0);
    assert_eq!(
        send(
            app.clone(),
            "/rpt/rpt1001/index",
            None,
            Some(&reader_cookie)
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        send(
            app.clone(),
            "/sso/sso1001/rat/create-session",
            Some("username=reader46&password=reader-password"),
            None
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM analytics_account_audit WHERE actor_id=$1 AND target_id=$2 AND action='disable_viewer' AND result='disabled'").bind(&admin).bind(&id).fetch_one(&pool).await.unwrap();
    assert_eq!(audits, 1);
    assert_eq!(
        send(app, "/rpt/rpt1001/index", None, Some(&admin_cookie))
            .await
            .status(),
        StatusCode::OK
    );
}
