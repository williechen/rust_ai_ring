#![cfg(feature = "postgres-integration")]
mod support;

use analytics_features::sso::sso1001::api_router::bootstrap;
use axum::Router;
use axum::body::Body;
use axum::http::Request;
use axum::http::StatusCode;
use axum::http::header;
use tower::ServiceExt;

async fn query(
    app: &Router,
    path: &str,
    cookies: &[String],
    bearer: bool,
) -> axum::response::Response {
    let mut request = Request::get(path).body(Body::empty()).unwrap();
    for cookie in cookies {
        request
            .headers_mut()
            .append(header::COOKIE, cookie.parse().unwrap());
    }
    if bearer {
        request.headers_mut().insert(
            header::AUTHORIZATION,
            "Bearer fixture-chat".parse().unwrap(),
        );
    }
    app.clone().oneshot(request).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn real_query_routes_reject_ambiguous_session_cookies(pool: sqlx::PgPool) {
    bootstrap::initialize(&pool, "day37-first-password".into())
        .await
        .unwrap();
    // 測試資料模擬已完成首次改密碼；直接寫入 SQL 不代表已驗收畫面流程。
    sqlx::query("UPDATE uac_user SET is_init_pd=false WHERE lower(user_acnt)='admin'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO product_events(source_app,event_id,schema_version,event_type)
        VALUES('web_chat',$1,1,'chat.message.persisted')",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .execute(&pool)
    .await
    .unwrap();
    let app = support::app(pool.clone(), "fixture-chat", "fixture-pet");
    let login = app
        .clone()
        .oneshot(
            Request::post("/sso/sso1001/rat/create-session")
                .header(header::ORIGIN, "http://127.0.0.1:3100")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("username=admin&password=day37-first-password"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    assert_eq!(login.headers()[header::LOCATION], "/rpt/rpt1001/index");
    let cookie = support::http::response_cookie(&login);
    let invalid = format!("analytics_session={}", "0".repeat(64));
    let paths = [
        "/rpt/rpt1001/rat/read-summary/web_chat",
        "/rpt/rpt1001/rat/read-event-summary/web_chat/chat.message.persisted",
    ];
    for path in paths {
        assert_eq!(
            query(&app, path, &[], false).await.status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            query(&app, path, &[], true).await.status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            query(&app, path, &[cookie.clone()], false).await.status(),
            StatusCode::OK
        );
        for ambiguous in [
            vec![format!("{cookie}; {invalid}")],
            vec![cookie.clone(), invalid.clone()],
            vec![invalid.clone(), cookie.clone()],
            vec![format!("{cookie}; {cookie}")],
            vec![format!("{cookie}; analytics_session")],
        ] {
            let response = query(&app, path, &ambiguous, false).await;
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
            assert!(!response.headers().contains_key(header::SET_COOKIE));
        }
        // 其他 Cookie 名稱可以共存；拒絕歧義輸入不應撤銷原有效工作階段。
        assert_eq!(
            query(&app, path, &[format!("theme=dark; {cookie}")], false)
                .await
                .status(),
            StatusCode::OK
        );
    }
    sqlx::query("UPDATE uac_user SET is_init_pd=true WHERE lower(user_acnt)='admin'")
        .execute(&pool)
        .await
        .unwrap();
    for path in paths {
        assert_eq!(
            query(&app, path, &[cookie.clone()], false).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    sqlx::query("UPDATE uac_user SET is_init_pd=false WHERE lower(user_acnt)='admin'")
        .execute(&pool)
        .await
        .unwrap();
    let dashboard = query(&app, "/rpt/rpt1001/index", &[cookie.clone()], false).await;
    assert_eq!(dashboard.status(), StatusCode::OK);
    let html = support::http::body_text(dashboard).await;
    let csrf = html
        .split("action=\"/sso/sso1001/rat/delete-session\"")
        .nth(1)
        .unwrap()
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let logout = app
        .clone()
        .oneshot(
            Request::post("/sso/sso1001/rat/delete-session")
                .header(header::ORIGIN, "http://127.0.0.1:3100")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("csrf={csrf}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::SEE_OTHER);
    for path in paths {
        assert_eq!(
            query(&app, path, &[cookie.clone()], false).await.status(),
            StatusCode::UNAUTHORIZED
        );
    }
}
