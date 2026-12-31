#![cfg(feature = "postgres-integration")]

use analytics_features::evi::evi1001::api_router::ingestion::IngestState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use axum::body::Body;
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

async fn send(
    app: axum::Router,
    path: &str,
    body: Option<&str>,
    cookie: Option<&str>,
) -> axum::response::Response {
    let mut r = if body.is_some() {
        Request::post(path)
            .header("origin", "http://127.0.0.1:3100")
            .header("content-type", "application/x-www-form-urlencoded")
    } else {
        Request::get(path)
    };
    if let Some(c) = cookie {
        r = r.header(header::COOKIE, c);
    }
    app.oneshot(
        r.body(body.map_or_else(Body::empty, |s| Body::from(s.to_owned())))
            .unwrap(),
    )
    .await
    .unwrap()
}

fn cookie(r: &axum::response::Response) -> String {
    r.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned()
}

#[sqlx::test(migrations = "./migrations")]
async fn password_change_is_atomic_revokes_all_sessions_and_requires_relogin(pool: sqlx::PgPool) {
    analytics_features::sso::sso1001::api_router::bootstrap::initialize(
        &pool,
        "lesson-only-password".into(),
    )
    .await
    .unwrap();
    let login = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-only-password"),
        None,
    )
    .await;
    let c = cookie(&login);
    // 密碼變更必須支援受保護的 POST，不能以不支援方法回應取代。
    let denied=send(app(pool.clone()),"/sso/sso1002/rat/update-password",Some("current_password=lesson-only-password&new_password=new-lesson-password&confirm_password=new-lesson-password&email=learner%40example.test&csrf=wrong"),Some(&c)).await;
    println!("Denied response: {:?}", denied);
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let page = send(app(pool.clone()), "/sso/sso1002/index", None, Some(&c)).await;
    let html = String::from_utf8(
        axum::body::to_bytes(page.into_body(), 10000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let csrf = html
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert_eq!(csrf.len(), 64);
    let body = format!(
        "current_password=lesson-only-password&new_password=new-lesson-password&confirm_password=new-lesson-password&email=learner%40example.test&csrf={csrf}"
    );
    let wrong = body.replace(
        "current_password=lesson-only-password",
        "current_password=wrong-password",
    );
    assert_eq!(
        send(
            app(pool.clone()),
            "/sso/sso1002/rat/update-password",
            Some(&wrong),
            Some(&c)
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let mismatch = body.replace(
        "confirm_password=new-lesson-password",
        "confirm_password=not-matching-password",
    );
    assert_eq!(
        send(
            app(pool.clone()),
            "/sso/sso1002/rat/update-password",
            Some(&mismatch),
            Some(&c)
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let foreign = app(pool.clone())
        .oneshot(
            Request::post("/sso/sso1002/rat/update-password")
                .header("origin", "https://foreign.example")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", &c)
                .body(Body::from(body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(foreign.status(), StatusCode::FORBIDDEN);
    sqlx::query("INSERT INTO uac_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('other','other','unused','learner@example.test','Other','active',FALSE,now(),now())").execute(&pool).await.unwrap();
    assert_eq!(
        send(
            app(pool.clone()),
            "/sso/sso1002/rat/update-password",
            Some(&body),
            Some(&c)
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let flag: bool =
        sqlx::query_scalar("SELECT is_init_pd FROM uac_user WHERE lower(user_acnt)='admin'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(flag);
    assert_eq!(
        send(
            app(pool.clone()),
            "/rpt/rpt1001/rat/read-summary/web_chat",
            None,
            Some(&c)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("DELETE FROM uac_user WHERE id='other'")
        .execute(&pool)
        .await
        .unwrap();
    let second = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-only-password"),
        None,
    )
    .await;
    let c2 = cookie(&second);
    sqlx::query(
        "UPDATE uac_login_attempt SET failures='3',next_delay='60',blocked_until='99999999999'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let done = send(
        app(pool.clone()),
        "/sso/sso1002/rat/update-password",
        Some(&body),
        Some(&c),
    )
    .await;
    let attempts: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_login_attempt")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(attempts, 0);
    assert_eq!(done.status(), StatusCode::SEE_OTHER);
    let owner: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let audit: Vec<(String, String, String, bool)> = sqlx::query_as(
        "SELECT actor_id,target_id,result,created_at IS NOT NULL
         FROM analytics_account_audit WHERE action='change_own_password'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(audit, vec![(owner.clone(), owner, "changed".into(), true)]);
    assert_eq!(done.headers()[header::LOCATION], "/sso/sso1001/index");
    assert!(
        done.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_login_session")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    for old in [&c, &c2] {
        assert_eq!(
            send(
                app(pool.clone()),
                "/rpt/rpt1001/rat/read-summary/web_chat",
                None,
                Some(old)
            )
            .await
            .status(),
            StatusCode::UNAUTHORIZED
        );
    }
    let row: (bool, String, String) = sqlx::query_as(
        "SELECT is_init_pd,user_email,user_pd FROM uac_user WHERE lower(user_acnt)='admin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!row.0);
    assert_eq!(row.1, "learner@example.test");
    assert_ne!(row.2, "new-lesson-password");
    assert_eq!(
        send(
            app(pool.clone()),
            "/sso/sso1001/rat/create-session",
            Some("username=admin&password=lesson-only-password"),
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
    let login = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=new-lesson-password"),
        None,
    )
    .await;
    assert_eq!(login.headers()[header::LOCATION], "/rpt/rpt1001/index");
    assert_eq!(
        send(
            app(pool.clone()),
            "/rpt/rpt1001/index",
            None,
            Some(&cookie(&login))
        )
        .await
        .status(),
        StatusCode::OK
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn duplicate_migration_stops_and_revocation_failure_rolls_back(pool: sqlx::PgPool) {
    analytics_features::sso::sso1001::api_router::bootstrap::initialize(
        &pool,
        "lesson-only-password".into(),
    )
    .await
    .unwrap();
    sqlx::query("DROP INDEX uq_uac_user_email")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO uac_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('duplicate','other','unused',' ADMIN@LOCALHOST.INVALID ','Other','active',FALSE,now(),now())").execute(&pool).await.unwrap();
    assert!(
        sqlx::raw_sql(include_str!(
            "../migrations/20261021071000_unique_account_email.sql"
        ))
        .execute(&pool)
        .await
        .is_err()
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_user")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2); // 不刪除既有資料來強迫遷移通過。
    sqlx::query("DELETE FROM uac_user WHERE id='duplicate'")
        .execute(&pool)
        .await
        .unwrap(); // 只在隔離測試資料中手動解除衝突。
    sqlx::raw_sql(include_str!(
        "../migrations/20261021071000_unique_account_email.sql"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let login = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-only-password"),
        None,
    )
    .await;
    let c = cookie(&login);
    let page = send(app(pool.clone()), "/sso/sso1002/index", None, Some(&c)).await;
    let html = String::from_utf8(
        axum::body::to_bytes(page.into_body(), 10000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let csrf = html
        .split("name=\"csrf\" value=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let before: String = sqlx::query_scalar("SELECT user_pd FROM uac_user")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::raw_sql("CREATE FUNCTION fixture_fail_revoke() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture'; END; $$; CREATE TRIGGER fixture_fail_revoke BEFORE DELETE ON uac_login_session FOR EACH ROW EXECUTE FUNCTION fixture_fail_revoke();").execute(&pool).await.unwrap();
    let body = format!(
        "current_password=lesson-only-password&new_password=new-lesson-password&confirm_password=new-lesson-password&email=learner%40example.test&csrf={csrf}"
    );
    assert_eq!(
        send(
            app(pool.clone()),
            "/sso/sso1002/rat/update-password",
            Some(&body),
            Some(&c)
        )
        .await
        .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let row: (String, bool, String) =
        sqlx::query_as("SELECT user_pd,is_init_pd,user_email FROM uac_user")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row, (before, true, "admin@localhost.invalid".into()));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_login_session")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        send(
            app(pool.clone()),
            "/rpt/rpt1001/rat/read-summary/web_chat",
            None,
            Some(&c)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );

    sqlx::query("DROP TRIGGER fixture_fail_revoke ON uac_login_session")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_login_attempt SET failures='2'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(
        "CREATE FUNCTION fixture_fail_password_audit() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
           IF NEW.action='change_own_password' THEN RAISE EXCEPTION 'fixture'; END IF;
           RETURN NEW;
         END $$;
         CREATE TRIGGER fixture_fail_password_audit BEFORE INSERT ON analytics_account_audit
         FOR EACH ROW EXECUTE FUNCTION fixture_fail_password_audit();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let failure = send(
        app(pool.clone()),
        "/sso/sso1002/rat/update-password",
        Some(&body),
        Some(&c),
    )
    .await;
    assert_eq!(failure.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(!failure.headers().contains_key(header::SET_COOKIE));
    let after: (String, bool, String) =
        sqlx::query_as("SELECT user_pd,is_init_pd,user_email FROM uac_user")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after, row);
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_login_session")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 1);
    let failures: String = sqlx::query_scalar("SELECT failures FROM uac_login_attempt")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(failures, "2");
    let audit_count: i64 = sqlx::query_scalar("SELECT count(*) FROM analytics_account_audit")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audit_count, 0);

    #[sqlx::test(migrations = "./migrations")]
    async fn change_page_has_connected_labels_and_existing_csrf(pool: sqlx::PgPool) {
        analytics_features::sso::sso1001::api_router::bootstrap::initialize(
            &pool,
            "lesson-only-password".into(),
        )
        .await
        .unwrap();
        let login = send(
            app(pool.clone()),
            "/sso/sso1001/rat/create-session",
            Some("username=admin&password=lesson-only-password"),
            None,
        )
        .await;
        assert_eq!(login.status(), StatusCode::SEE_OTHER);
        let c = cookie(&login);
        let page = send(app(pool.clone()), "/sso/sso1002/index", None, Some(&c)).await;
        assert_eq!(page.status(), StatusCode::OK);
        assert!(page.headers().contains_key(header::SET_COOKIE));
        let bytes = axum::body::to_bytes(page.into_body(), 16000).await.unwrap();
        let html = String::from_utf8(bytes.to_vec()).unwrap();
        assert_eq!(html.matches("<!doctype html>").count(), 1);
        assert!(html.contains("for=\"change-current\""));
        assert!(html.contains("id=\"change-current\""));
        assert!(html.contains("action=\"/sso/sso1002/rat/update-password\""));
        assert!(html.contains("首次登入須更換密碼與Email"));
        let csrf = html
            .split("name=\"csrf\" value=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        assert_eq!(csrf.len(), 64);
        assert!(csrf.bytes().all(|b| b.is_ascii_hexdigit()));
        // 沒有 Cookie 的同一個正式 router，仍不可取得表單。
        assert_eq!(
            send(app(pool), "/sso/sso1002/index", None, None)
                .await
                .status(),
            StatusCode::UNAUTHORIZED
        );
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn sso1001_integration_011_expired_password_form_allows_fresh_login_without_a_session(
    pool: sqlx::PgPool,
) {
    analytics_features::sso::sso1001::api_router::bootstrap::initialize(
        &pool,
        "lesson-only-password".into(),
    )
    .await
    .unwrap();
    let login = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-only-password"),
        None,
    )
    .await;
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    let c = cookie(&login);
    sqlx::query("UPDATE uac_login_session SET expires_at=EXTRACT(EPOCH FROM NOW())::BIGINT - 1")
        .execute(&pool)
        .await
        .unwrap();
    for old_session in [Some(c.as_str()), None] {
        let denied = send(app(pool.clone()), "/sso/sso1002/index", None, old_session).await;
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        assert!(!denied.headers().contains_key(header::SET_COOKIE));
        let denied = String::from_utf8(
            axum::body::to_bytes(denied.into_body(), 16000)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(
            denied.contains(r#"href="/sso/sso1001/index""#),
            "改密有效憑證消失時須能回到登入：{denied}"
        );
        assert!(!denied.contains(r#"name="csrf""#));
        assert!(!denied.contains(r#"action="/sso/sso1002/rat/update-password""#));
    }
    assert_eq!(
        send(app(pool.clone()), "/sso/sso1001/index", None, None)
            .await
            .status(),
        StatusCode::OK
    );
    let relogin = send(
        app(pool),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-only-password"),
        None,
    )
    .await;
    assert_eq!(relogin.status(), StatusCode::SEE_OTHER);
    assert_eq!(relogin.headers()[header::LOCATION], "/sso/sso1002/index");
}
