#![cfg(feature = "postgres-integration")]
mod support;
use axum::http::StatusCode;
use axum::http::header;
use support::http::send;

fn app(pool: sqlx::PgPool) -> axum::Router {
    support::app(pool, "fixture-chat", "fixture-pet")
}
#[sqlx::test(migrations = "./migrations")]
async fn persistent_account_wait_blocks_even_correct_password(pool: sqlx::PgPool) {
    support::admin(&pool, "lesson-only-password").await;
    let bad = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=wrong-password"),
        None,
    )
    .await;
    assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    let ok = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=ADMIN&password=lesson-only-password"),
        None,
    )
    .await;
    assert_eq!(ok.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(ok.headers().contains_key(header::RETRY_AFTER));
}

async fn expire(pool: &sqlx::PgPool) {
    sqlx::query("UPDATE uac_login_attempt SET blocked_until='0'")
        .execute(pool)
        .await
        .unwrap();
}

async fn state(pool: &sqlx::PgPool) -> (String, String, String) {
    sqlx::query_as("SELECT failures,next_delay,blocked_until FROM uac_login_attempt")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn reopen_no_extension_double_reset_and_rollback(pool: sqlx::PgPool) {
    use support::http::body_text;
    support::admin(&pool, "lesson-only-password").await;
    let bad = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=wrong-password"),
        None,
    )
    .await;
    assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    let before = state(&pool).await;
    assert_eq!((&before.0, &before.1), (&"1".to_owned(), &"15".to_owned()));
    let options = pool.connect_options();
    pool.close().await;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(3)
        .connect_with((*options).clone())
        .await
        .unwrap();
    for payload in [
        "username=ADMIN&password=lesson-only-password",
        "username=admin&password=",
    ] {
        let res = send(
            app(pool.clone()),
            "/sso/sso1001/rat/create-session",
            Some(payload),
            None,
        )
        .await;
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        let body = body_text(res).await;
        assert!(body.contains("請等待"));
        assert!(body.contains("<form"));
        assert!(!body.contains("lesson-only-password"));
        assert_eq!(state(&pool).await, before);
    }
    expire(&pool).await;
    assert_eq!(
        send(
            app(pool.clone()),
            "/sso/sso1001/rat/create-session",
            Some("username=admin&password=wrong-password"),
            None
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(state(&pool).await.1, "30");
    expire(&pool).await;
    // Session 寫入失敗時，等待清零必須一併回滾。
    sqlx::query("CREATE FUNCTION reject_day52_session() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture insert failure'; END $$").execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER reject_day52 BEFORE INSERT ON uac_login_session FOR EACH ROW EXECUTE FUNCTION reject_day52_session()").execute(&pool).await.unwrap();
    assert_eq!(
        send(
            app(pool.clone()),
            "/sso/sso1001/rat/create-session",
            Some("username=admin&password=lesson-only-password"),
            None
        )
        .await
        .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(state(&pool).await.0, "2");
    sqlx::query("DROP TRIGGER reject_day52 ON uac_login_session")
        .execute(&pool)
        .await
        .unwrap();
    let ok = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-only-password"),
        None,
    )
    .await;
    assert_eq!(ok.status(), StatusCode::SEE_OTHER);
    assert_eq!(ok.headers()[header::LOCATION], "/sso/sso1002/index");
    assert_eq!(state(&pool).await, ("0".into(), "0".into(), "0".into()));
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE")
        .execute(&pool)
        .await
        .unwrap();
    let ready = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=lesson-only-password"),
        None,
    )
    .await;
    assert_eq!(ready.headers()[header::LOCATION], "/rpt/rpt1001/index");
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_failures_are_one_failure_plus_one_pending(pool: sqlx::PgPool) {
    support::admin(&pool, "lesson-only-password").await;
    let a = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=wrong-password"),
        None,
    );
    let b = send(
        app(pool.clone()),
        "/sso/sso1001/rat/create-session",
        Some("username=ADMIN&password=wrong-password"),
        None,
    );
    let (a, b) = tokio::join!(a, b);
    let mut statuses = vec![a.status().as_u16(), b.status().as_u16()];
    statuses.sort();
    assert_eq!(statuses, vec![401, 429]);
    assert_eq!(state(&pool).await.0, "1");
}

#[sqlx::test(migrations = "./migrations")]
async fn waiting_state_changed_after_read_rejects_the_stale_attempt(pool: sqlx::PgPool) {
    use analytics_features::sso::sso1001::sql_service::attempt::LoginAttempt;
    support::admin(&pool, "lesson-only-password").await;
    let first = LoginAttempt::read(&pool, "admin").await.unwrap().unwrap();
    let stale = LoginAttempt::read(&pool, "ADMIN").await.unwrap().unwrap();
    assert_eq!(first.reject().await.unwrap().as_deref(), Some("15"));
    assert_eq!(stale.reject().await.unwrap(), None);
    // 先前讀到可登入的正確密碼，不能越過已生效的等待。
    assert_eq!(
        stale.accept(&"a".repeat(64), "fixture").await.unwrap(),
        None
    );
    assert_eq!(state(&pool).await.0, "1");
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_login_session")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0);

    expire(&pool).await;
    let changed = LoginAttempt::read(&pool, "admin").await.unwrap().unwrap();
    sqlx::query("UPDATE uac_user SET user_pd='changed'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        changed.accept(&"b".repeat(64), "fixture").await.unwrap(),
        None
    );
    assert_eq!(state(&pool).await.0, "1");
}

#[sqlx::test(migrations = "./migrations")]
async fn concurrent_correct_logins_all_succeed(pool: sqlx::PgPool) {
    support::admin(&pool, "lesson-only-password").await;
    let login = || {
        send(
            app(pool.clone()),
            "/sso/sso1001/rat/create-session",
            Some("username=admin&password=lesson-only-password"),
            None,
        )
    };
    let (a, b, c) = tokio::join!(login(), login(), login());
    for response in [a, b, c] {
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
    }
}
