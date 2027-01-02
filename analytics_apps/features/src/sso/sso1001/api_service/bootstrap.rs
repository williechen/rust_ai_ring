//! SSO1001 預設管理員初始化。
use argon2::Argon2;
use argon2::PasswordHasher;

use crate::sso::sso1001::sql_service::bootstrap::{create_admin, existing_admin};

/// 只在空帳號庫建立預設管理員；存在資料時不改任何帳密或狀態。
pub async fn ensure_default(pool: &sqlx::PgPool) -> Result<String, String> {
    if let Some(id) = existing_admin(pool).await? {
        // 既有帳號保留目前授權，包含使用者刻意撤銷的角色權限。
        return Ok(id);
    }
    // 使用 Argon2 密碼雜湊器提供的隨機鹽值，不儲存明碼。
    let hash = tokio::task::spawn_blocking(|| {
        Argon2::default()
            .hash_password(b"admin")
            .map(|h| h.to_string())
            .map_err(|_| "密碼雜湊失敗".to_owned())
    })
    .await
    .map_err(|_| "密碼工作失敗".to_owned())??;
    if let Some(id) = create_admin(pool, &hash).await? {
        return Ok(id);
    }
    // 其他程序已先完成初始化，沿用其建立的管理員。
    existing_admin(pool)
        .await?
        .ok_or_else(|| "管理員初始化未完成".to_owned())
}

#[cfg(all(test, feature = "postgres-integration"))]
mod default_tests {
    use crate::sso::sso1001::api_service::bootstrap::ensure_default;
    use argon2::Argon2;
    use argon2::PasswordHash;
    use argon2::PasswordVerifier;
    use axum::body::Body;
    use axum::body::to_bytes;
    use axum::http::Request;
    use axum::http::StatusCode;
    use sha2::Digest;
    use sha2::Sha256;
    use std::sync::Arc;
    use tower::ServiceExt;

    #[sqlx::test(migrations = "./migrations")]
    async fn parallel_start_preserves_one_salted_admin(pool: sqlx::PgPool) {
        let (a, b) = tokio::join!(ensure_default(&pool), ensure_default(&pool));
        assert_eq!(a.unwrap(), b.unwrap());
        let rows: Vec<(String, bool)> = sqlx::query_as(
            "SELECT user_pd,is_init_pd FROM uac_user WHERE lower(user_acnt)='admin'",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].1);
        let hash = rows[0].0.clone();
        assert_ne!(hash, "admin");
        Argon2::default()
            .verify_password(b"admin", &PasswordHash::new(&hash).unwrap())
            .unwrap();
        ensure_default(&pool).await.unwrap();
        let after: String =
            sqlx::query_scalar("SELECT user_pd FROM uac_user WHERE user_acnt='admin'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(after, hash);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn real_login_change_and_restart_never_reset_password(pool: sqlx::PgPool) {
        ensure_default(&pool).await.unwrap();
        let app = crate::routes(
            crate::config::state::AppState::new(
                pool.clone(),
                Arc::new(crate::evi::evi1001::api_router::ingestion::IngestTokens {
                    chat: "fixture-chat".into(),
                    pet: "fixture-pet".into(),
                }),
            ),
            &leptos_config::LeptosOptions::builder()
                .output_name("rust_ai_analytics")
                .build(),
        );
        let login_page = app
            .clone()
            .oneshot(
                Request::get("/sso/sso1001/index")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_page.status(), StatusCode::OK);
        let body = to_bytes(login_page.into_body(), 16384).await.unwrap();
        assert!(
            std::str::from_utf8(&body)
                .unwrap()
                .contains("analytics-password")
        );

        let login = app
            .clone()
            .oneshot(
                Request::post("/sso/sso1001/rat/create-session")
                    .header("origin", "http://127.0.0.1:3100")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from("username=admin&password=admin"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login.status(), StatusCode::SEE_OTHER);
        assert_eq!(login.headers()["location"], "/sso/sso1002/index");
        let cookie = login.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let raw = cookie.strip_prefix("analytics_session=").unwrap();
        let csrf: String = Sha256::digest(format!("change-password:{raw}").as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();

        let denied = app
            .clone()
            .oneshot(
                Request::get("/rpt/rpt1001/index")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::SEE_OTHER);
        assert_eq!(denied.headers()["location"], "/sso/sso1002/index");
        let change_page = app
            .clone()
            .oneshot(
                Request::get("/sso/sso1002/index")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(change_page.status(), StatusCode::OK);
        let body = to_bytes(change_page.into_body(), 16384).await.unwrap();
        assert!(
            std::str::from_utf8(&body)
                .unwrap()
                .contains("change-current")
        );

        let changed = app.clone().oneshot(Request::post("/sso/sso1002/rat/update-password")
            .header("origin", "http://127.0.0.1:3100")
            .header("cookie", &cookie)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(format!("current_password=admin&new_password=changed-pass-34&confirm_password=changed-pass-34&email=admin%40example.test&csrf={csrf}"))).unwrap()
        ).await.unwrap();
        assert_eq!(changed.status(), StatusCode::SEE_OTHER);
        assert_eq!(changed.headers()["location"], "/sso/sso1001/index");
        let before: (String, String, bool) = sqlx::query_as(
            "SELECT user_pd,user_email,is_init_pd FROM uac_user WHERE user_acnt='admin'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(before.1, "admin@example.test");
        assert!(!before.2);
        ensure_default(&pool).await.unwrap(); // 與重啟啟動路徑相同。
        let after: (String, String, bool) = sqlx::query_as(
            "SELECT user_pd,user_email,is_init_pd FROM uac_user WHERE user_acnt='admin'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(after, before);
        let stale = app
            .clone()
            .oneshot(
                Request::get("/rpt/rpt1001/rat/read-summary/web_chat")
                    .header("cookie", &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stale.status(), StatusCode::UNAUTHORIZED);
        for (password, expected) in [
            ("admin", StatusCode::UNAUTHORIZED),
            ("changed-pass-34", StatusCode::SEE_OTHER),
        ] {
            // 測試資料先結束等待，再驗證正確密碼可登入。
            sqlx::query("UPDATE uac_login_attempt SET blocked_until='0'")
                .execute(&pool)
                .await
                .unwrap();
            let result = app
                .clone()
                .oneshot(
                    Request::post("/sso/sso1001/rat/create-session")
                        .header("origin", "http://127.0.0.1:3100")
                        .header("content-type", "application/x-www-form-urlencoded")
                        .body(Body::from(format!("username=admin&password={password}")))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(result.status(), expected);
            if expected == StatusCode::SEE_OTHER {
                assert_eq!(result.headers()["location"], "/rpt/rpt1001/index");
            }
        }
    }
}
