// A16 / A02-A05. Requires the existing disposable SQLx PostgreSQL fixture.
#![cfg(feature = "postgres-integration")]

mod support;
use support::http::{body_text, form_csrf, response_cookie, send};

use analytics_features::sso::sso1001::api_router::bootstrap;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use sqlx::PgPool;
use tower::ServiceExt;

const PATH: &str = "/sdm/sdm1001/index";
const REGISTER: &str = "/sdm/sdm1001/rat/register-source";
const PASSWORD: &str = "fixture-source-password";

async fn login(app: &Router, actor: &str) -> String {
    let r = send(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        Some(&format!("username={actor}&password={PASSWORD}")),
        None,
    )
    .await;
    assert_eq!(r.status(), StatusCode::SEE_OTHER);
    response_cookie(&r)
}

async fn setup(pool: &PgPool, app: &Router) -> (String, String) {
    let admin = bootstrap::initialize(pool, PASSWORD.into()).await.unwrap();
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&admin)
        .execute(pool)
        .await
        .unwrap();
    let cookie = login(app, "admin").await;
    (admin, cookie)
}

async fn second_user(pool: &PgPool, app: &Router, cookie: &str) -> (String, String) {
    let page = body_text(send(app.clone(), "/usr/usr1001/index", None, Some(cookie)).await).await;
    let csrf = form_csrf(&page, "/usr/usr1001/rat/create-account");
    let r = send(app.clone(), "/usr/usr1001/rat/create-account", Some(&format!("username=secondary&password={PASSWORD}&email=secondary%40example.test&chat=on&csrf={csrf}")), Some(cookie)).await;
    let secondary: String = sqlx::query_scalar(
        "UPDATE uac_user SET is_init_pd=FALSE WHERE user_acnt='secondary' RETURNING id",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    let cookie = login(app, "secondary").await;
    (secondary, cookie)
}

async fn grant(pool: &PgPool, owner: &str, acl: &str, decision: &str) {
    sqlx::query(
        "INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,$2,$3,now()) ON CONFLICT(user_id,acl_id) DO UPDATE SET acl_filter=EXCLUDED.acl_filter"
    ).bind(owner).bind(acl).bind(decision).execute(pool).await.unwrap();
}

async fn form(app: &Router, cookie: &str) -> String {
    let page = send(app.clone(), PATH, None, Some(cookie)).await;
    assert_eq!(page.status(), StatusCode::OK);
    form_csrf(&body_text(page).await, REGISTER)
}

async fn post(
    app: &Router,
    cookie: &str,
    csrf: &str,
    name: &str,
    code: &str,
) -> axum::response::Response {
    send(
        app.clone(),
        REGISTER,
        Some(&format!(
            "display_name={name}&source_code={code}&csrf={csrf}"
        )),
        Some(cookie),
    )
    .await
}

async fn totals(pool: &PgPool) -> (i64, i64) {
    (
        sqlx::query_scalar("SELECT count(*) FROM service_source")
            .fetch_one(pool)
            .await
            .unwrap(),
        sqlx::query_scalar(
            "SELECT count(*) FROM analytics_account_audit WHERE action='register_source'",
        )
        .fetch_one(pool)
        .await
        .unwrap(),
    )
}

#[sqlx::test(migrations = "./migrations")]
async fn sdm1001_integration_001_scopes_sessions_page_read_create_and_all_independently(
    pool: PgPool,
) {
    let app = support::app(pool.clone(), "fixture-chat", "fixture-pet");
    let (admin_id, admin) = setup(&pool, &app).await;
    let (user_id, user) = second_user(&pool, &app, &admin).await;
    let t = form(&app, &admin).await;

    for cookie in [None, Some("analytics_session=fixture-chat")] {
        assert_eq!(
            send(app.clone(), PATH, None, cookie).await.status(),
            StatusCode::UNAUTHORIZED
        );
    }
    let machine = app
        .clone()
        .oneshot(
            Request::get(PATH)
                .header(header::AUTHORIZATION, "Bearer fixture-chat")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(machine.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        send(app.clone(), PATH, None, Some(&user)).await.status(),
        StatusCode::FORBIDDEN
    );

    let forged: String =
        format!("display_name=forged&source_code=FAKE&csrf={t}&owner_id={user_id}");
    assert_eq!(
        send(app.clone(), REGISTER, Some(&forged), Some(&admin))
            .await
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let cross_site = app
        .clone()
        .oneshot(
            Request::post(REGISTER)
                .header(header::ORIGIN, "https://example.test")
                .header(header::COOKIE, &admin)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "display_name=forged&source_code=FAKE&csrf={t}"
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_site.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        post(&app, &admin, "wrong", "forged", "FAKE").await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(totals(&pool).await, (0, 0));

    assert_eq!(
        post(&app, &admin, &t, "owned_by_admin", "ABC")
            .await
            .status(),
        StatusCode::SEE_OTHER
    );
    grant(&pool, &user_id, "analytics-source-registry-read", "allow").await;
    assert_eq!(
        send(app.clone(), PATH, None, Some(&user)).await.status(),
        StatusCode::FORBIDDEN
    );

    grant(&pool, &user_id, "analytics-source-registry", "allow").await;
    let response = send(app.clone(), PATH, None, Some(&user)).await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = body_text(response).await;
    assert!(!html.contains("owned_by_admin"));
    assert!(!html.contains("id=\"register-source\""));
    assert_eq!(
        post(&app, &user, &t, "forged", "FAKE").await.status(),
        StatusCode::FORBIDDEN
    );

    grant(&pool, &user_id, "analytics-source-registry-create", "allow").await;
    let user_csrf = form(&app, &user).await;
    grant(&pool, &user_id, "analytics-source-registry-read", "deny").await;
    assert_eq!(
        send(app.clone(), PATH, None, Some(&user)).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        post(&app, &user, &user_csrf, "own_source", "ABC")
            .await
            .status(),
        StatusCode::CREATED
    );
    grant(&pool, &user_id, "analytics-source-registry-read", "allow").await;
    let html = body_text(send(app.clone(), PATH, None, Some(&user)).await).await;
    assert!(html.contains("own_source"));
    assert!(!html.contains("owned_by_admin"));

    let html = body_text(send(app.clone(), PATH, None, Some(&admin)).await).await;
    assert!(html.contains("own_source") && html.contains("owned_by_admin"));
    grant(
        &pool,
        &admin_id,
        "analytics-source-registry-read-all",
        "deny",
    )
    .await;
    let html = body_text(send(app.clone(), PATH, None, Some(&admin)).await).await;
    assert!(!html.contains("own_source") && html.contains("owned_by_admin"));
    grant(&pool, &admin_id, "analytics-token", "deny").await;
    assert_eq!(
        send(app.clone(), PATH, None, Some(&admin)).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        post(&app, &admin, &t, "not_allowed", "NO").await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(totals(&pool).await, (2, 2));
}

#[sqlx::test(migrations = "./migrations")]
async fn sdm1001_integration_002_failed_audit_rolls_back_and_registration_never_authorizes_ingestion(
    pool: PgPool,
) {
    let app = support::app(pool.clone(), "fixture-chat", "fixture-pet");
    let (_, admin) = setup(&pool, &app).await;
    let t = form(&app, &admin).await;
    sqlx::query("ALTER TABLE analytics_account_audit ADD CONSTRAINT test_reject_registration CHECK(action <> 'register_source')").execute(&pool).await.unwrap();
    let unavailable = post(&app, &admin, &t, "untouched", "AuditFailure").await;
    assert_eq!(unavailable.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(body_text(unavailable).await.contains("暫時無法取得結果"));
    assert_eq!(totals(&pool).await, (0, 0));
    sqlx::query("ALTER TABLE analytics_account_audit DROP CONSTRAINT test_reject_registration")
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        post(&app, &admin, &t, "new", "Unpaired").await.status(),
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        post(&app, &admin, &t, "duplicate", "Unpaired")
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        post(&app, &admin, &t, "invalid", "bad%2Fcode")
            .await
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(totals(&pool).await, (1, 1));

    async fn ingest(app: &Router, source: &str, auth: Option<&str>, admin: &str) -> StatusCode {
        let body = serde_json::json!({"source_app":source, "event_id":uuid::Uuid::new_v4(), "schema_version":1, "event_type":"source.registration"});
        let mut req = Request::post("/evi/evi1001/rat/create-event")
            .header(header::COOKIE, admin)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(auth) = auth {
            req = req.header(header::AUTHORIZATION, auth);
        }
        app.clone()
            .oneshot(req.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap()
            .status()
    }
    let rejected = ingest(&app, "Unpaired", Some("Bearer fixture-chat"), &admin).await;
    assert!(
        rejected.is_client_error(),
        "unpaired registration is not machine provisioning: {rejected}"
    );
    assert_eq!(
        ingest(&app, "web_chat", None, &admin).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        ingest(&app, "web_chat", Some("Bearer fixture-chat"), &admin).await,
        StatusCode::CREATED
    );
    assert_eq!(
        ingest(&app, "desktop_pet", Some("Bearer fixture-pet"), &admin).await,
        StatusCode::CREATED
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM product_events")
            .fetch_one(&pool)
            .await
            .unwrap(),
        2
    );
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM service_source s JOIN analytics_account_audit a ON a.target_id=s.source_id::text AND a.actor_id=s.owner_id WHERE a.action='register_source'").fetch_one(&pool).await.unwrap(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn sdm1001_integration_003_source_registration_audit_enforces_scope(pool: PgPool) {
    let app = support::app(pool.clone(), "fixture-chat", "fixture-pet");
    let (_, admin) = setup(&pool, &app).await;
    let (user_id, user) = second_user(&pool, &app, &admin).await;
    let admin_csrf = form(&app, &admin).await;
    assert_eq!(
        post(&app, &admin, &admin_csrf, "TrackAdmin", "SAME")
            .await
            .status(),
        StatusCode::SEE_OTHER
    );
    let admin_id: String = sqlx::query_scalar(
        "SELECT source_id::text FROM service_source WHERE display_name='TrackAdmin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    for action in [
        "analytics-source-registry",
        "analytics-source-registry-read",
        "analytics-source-registry-create",
    ] {
        grant(&pool, &user_id, action, "allow").await;
    }
    let user_csrf = form(&app, &user).await;
    assert_eq!(
        post(&app, &user, &user_csrf, "TrackSecondary", "SAME")
            .await
            .status(),
        StatusCode::SEE_OTHER
    );
    let user_source: String = sqlx::query_scalar(
        "SELECT source_id::text FROM service_source WHERE display_name='TrackSecondary'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let audit = format!("/sdm/sdm1001/list-source-registration-audit/{user_source}");
    let admin_audit = format!("/sdm/sdm1001/list-source-registration-audit/{admin_id}");
    let listing = body_text(send(app.clone(), PATH, None, Some(&user)).await).await;
    assert!(listing.contains(&audit));
    assert!(!listing.contains(&admin_audit));
    assert_eq!(
        send(app.clone(), &audit, None, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let own = send(app.clone(), &audit, None, Some(&user)).await;
    assert_eq!(own.status(), StatusCode::OK);
    let own = body_text(own).await;
    assert!(own.contains("TrackSecondary"));
    assert!(own.contains("<td>secondary</td>"));
    assert!(own.contains("<td>已登錄</td>"));
    assert!(!own.contains("TrackAdmin"));
    assert_eq!(
        send(app.clone(), &admin_audit, None, Some(&user))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(app.clone(), &audit, None, Some(&admin)).await.status(),
        StatusCode::OK
    );
    let machine = app
        .clone()
        .oneshot(
            Request::get(audit.as_str())
                .header(header::AUTHORIZATION, "Bearer fixture-chat")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(machine.status(), StatusCode::UNAUTHORIZED);
    grant(&pool, &user_id, "analytics-source-registry-read", "deny").await;
    let refused = send(app, &audit, None, Some(&user)).await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(!refused.headers().contains_key(header::SET_COOKIE));
}
