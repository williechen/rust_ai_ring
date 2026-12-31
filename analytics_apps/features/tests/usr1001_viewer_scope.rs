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

fn token(html: &str, action: &str) -> String {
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
async fn usr1001_integration_002_account_search_filters_active_viewers_literally(
    pool: sqlx::PgPool,
) {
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
    let cookie = response_cookie(&login);
    let page = send(app.clone(), "/usr/usr1001/index", None, Some(&cookie)).await;
    let csrf = token(&body_text(page).await, "/usr/usr1001/rat/create-account");
    for name in ["search-alpha", "search-beta"] {
        let form = format!(
            "username={name}&password=reader-password&email={name}%40example.test&chat=on&csrf={csrf}"
        );
        let created = send(
            app.clone(),
            "/usr/usr1001/rat/create-account",
            Some(&form),
            Some(&cookie),
        )
        .await;
        assert_eq!(created.status(), StatusCode::SEE_OTHER);
    }
    let page = send(
        app.clone(),
        "/usr/usr1001/index?q=ALPHA",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = body_text(page).await;
    assert!(html.contains("search-alpha"));
    assert!(!html.contains("search-beta"));
    assert!(html.contains("name=\"q\""));
    let page = send(app, "/usr/usr1001/index?q=%25", None, Some(&cookie)).await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = body_text(page).await;
    assert!(!html.contains("search-alpha"));
    assert!(!html.contains("search-beta"));
}

/// 以獨立 PostgreSQL 測試庫走正常人員入口，驗同一檢視者的即時 ACL 變更。
#[sqlx::test(migrations = "./migrations")]
async fn usr1001_integration_001_report_access_follows_viewer_acl_in_one_snapshot(
    pool: sqlx::PgPool,
) {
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
    let cookie = response_cookie(&login);
    let page = send(app.clone(), "/usr/usr1001/index", None, Some(&cookie)).await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = body_text(page).await;
    let csrf = token(&html, "/usr/usr1001/rat/create-account");
    let form = format!(
        "username=report-reader&password=reader-password&email=reader%40example.test&chat=on&csrf={csrf}"
    );
    assert_eq!(
        send(
            app.clone(),
            "/usr/usr1001/rat/create-account",
            Some(&form),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    let viewer: String =
        sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='report-reader'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let path = format!("/usr/usr1001/viewer-report-access?id={viewer}");
    assert_eq!(
        send(app.clone(), &path, None, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let initial = send(app.clone(), &path, None, Some(&cookie)).await;
    assert_eq!(initial.status(), StatusCode::OK);
    assert!(
        body_text(initial)
            .await
            .replace("<!>", "")
            .contains("<li>Chat：拒絕</li>")
    );
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&viewer)
        .execute(&pool)
        .await
        .unwrap();
    let before = send(app.clone(), &path, None, Some(&cookie)).await;
    assert_eq!(before.status(), StatusCode::OK);
    let before = body_text(before).await.replace("<!>", "");
    assert!(before.contains("<li>Chat：允許</li>"), "{before}");
    sqlx::query("DELETE FROM uac_user_acl WHERE user_id=$1 AND acl_id='analytics-chat'")
        .bind(&viewer)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,'analytics-chat','deny',now())")
        .bind(&viewer)
        .execute(&pool)
        .await
        .unwrap();
    let after = send(app, &path, None, Some(&cookie)).await;
    assert_eq!(after.status(), StatusCode::OK);
    let after = body_text(after).await.replace("<!>", "");
    assert!(after.contains("<li>Chat：拒絕</li>"), "{after}");
}

#[sqlx::test(migrations = "./migrations")]
async fn admin_creates_viewer_first_change_and_source_revoke_affects_same_session(
    pool: sqlx::PgPool,
) {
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
    let cookie = response_cookie(&login);
    // 權限分類不能使尚未實作的刪除路由憑空存在。
    {
        use tower::ServiceExt;
        let response = app
            .clone()
            .oneshot(
                axum::http::Request::delete("/usr/usr1001/rat/create-account")
                    .header(header::COOKIE, &cookie)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    let page = send(app.clone(), "/usr/usr1001/index", None, Some(&cookie)).await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = body_text(page).await;
    let csrf = token(&html, "/usr/usr1001/rat/create-account");
    let form = format!(
        "username=reader&password=reader-password&email=reader%40example.test&chat=on&csrf={csrf}"
    );
    assert_eq!(
        send(
            app.clone(),
            "/usr/usr1001/rat/create-account",
            Some(&form.replace(&csrf, "wrong")),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let created = send(
        app.clone(),
        "/usr/usr1001/rat/create-account",
        Some(&form),
        Some(&cookie),
    )
    .await;
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        created.headers()[header::LOCATION],
        "/usr/usr1001/index?created=1"
    );
    let encoded: String =
        sqlx::query_scalar("SELECT user_pd FROM uac_user WHERE user_acnt='reader'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(encoded.starts_with("$argon2"));
    assert!(!encoded.contains("reader-password"));
    assert_eq!(
        send(
            app.clone(),
            "/usr/usr1001/rat/create-account",
            Some(&form),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        send(
            app.clone(),
            "/usr/usr1001/rat/create-account",
            Some(&form.replace("username=reader", "username=reader2")),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let orphan: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_user WHERE user_acnt='reader2'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(orphan, 0);
    let login = send(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        Some("username=reader&password=reader-password"),
        None,
    )
    .await;
    assert_eq!(login.status(), StatusCode::SEE_OTHER);
    assert_eq!(login.headers()[header::LOCATION], "/sso/sso1002/index");
    let reader = response_cookie(&login);
    assert_eq!(
        send(
            app.clone(),
            "/rpt/rpt1001/rat/read-summary/web_chat",
            None,
            Some(&reader)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let page = body_text(send(app.clone(), "/sso/sso1002/index", None, Some(&reader)).await).await;
    let csrf = token(&page, "/sso/sso1002/rat/update-password");
    let changed=send(app.clone(),"/sso/sso1002/rat/update-password",Some(&format!("current_password=reader-password&new_password=changed-password&confirm_password=changed-password&email=reader%40example.test&csrf={csrf}")),Some(&reader)).await;
    assert_eq!(changed.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        send(app.clone(), "/rpt/rpt1001/index", None, Some(&reader))
            .await
            .status(),
        StatusCode::SEE_OTHER
    );
    let reader = response_cookie(
        &send(
            app.clone(),
            "/sso/sso1001/rat/create-session",
            Some("username=reader&password=changed-password"),
            None,
        )
        .await,
    );
    for path in [
        "/rpt/rpt1001/index?source=web_chat",
        "/rpt/rpt1001/rat/read-summary/web_chat",
        "/rpt/rpt1001/rat/read-event-summary/web_chat/chat.message.persisted",
        "/rpt/rpt1001/rat/export-summary/web_chat",
    ] {
        assert_eq!(
            send(app.clone(), path, None, Some(&reader)).await.status(),
            StatusCode::OK,
            "{path}"
        );
    }
    for path in [
        "/rpt/rpt1001/index?source=desktop_pet",
        "/rpt/rpt1001/rat/read-summary/desktop_pet",
        "/rpt/rpt1001/rat/read-event-summary/desktop_pet/pet.sleep",
        "/rpt/rpt1001/rat/export-summary/desktop_pet",
        "/usr/usr1001/index",
    ] {
        assert_eq!(
            send(app.clone(), path, None, Some(&reader)).await.status(),
            StatusCode::FORBIDDEN,
            "{path}"
        );
    }
    let csrf = token(
        &body_text(send(app.clone(), "/sso/sso1002/index", None, Some(&reader)).await).await,
        "/sso/sso1001/rat/delete-session",
    );
    assert_eq!(
        send(
            app.clone(),
            "/usr/usr1001/rat/create-account",
            Some(&format!(
                "username=evil&password=evil-password&email=evil%40example.test&chat=on&csrf={csrf}"
            )),
            Some(&reader)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query(
        "DELETE FROM uac_user_acl WHERE user_id=(SELECT id FROM uac_user WHERE user_acnt='reader')",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        send(
            app.clone(),
            "/rpt/rpt1001/rat/export-summary/web_chat",
            None,
            Some(&reader)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    // 僅有 Pet 來源權限的檢視者，重新登入後也能進入預設報表。
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) SELECT id,'analytics-pet','allow',now() FROM uac_user WHERE user_acnt='reader'")
        .execute(&pool).await.unwrap();
    let page = send(app.clone(), "/rpt/rpt1001/index", None, Some(&reader)).await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = body_text(page).await;
    assert!(html.contains("Pet 全部事件類型"));
    assert!(html.contains(">來源分析</a>"));
    assert!(html.contains("value=\"desktop_pet\""));
    assert!(!html.contains("value=\"web_chat\""));
    // 使用者個別新增的授權，可以提供角色原本不含的能力。
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) SELECT id,'analytics-accounts','allow',now() FROM uac_user WHERE user_acnt='reader'").execute(&pool).await.unwrap();
    let delegated = send(app.clone(), "/usr/usr1001/index", None, Some(&reader)).await;
    assert_eq!(delegated.status(), StatusCode::OK);
    assert!(
        !body_text(delegated)
            .await
            .contains("action=\"/usr/usr1001/rat/create-account\"")
    );
    // 即使畫面隱藏新增入口，偽造的直接請求仍須被伺服器拒絕。
    use sha2::Digest;
    use sha2::Sha256;
    let raw = reader.strip_prefix("analytics_session=").unwrap();
    let csrf: String = Sha256::digest(format!("create-account:{raw}").as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    // 允許頁面不代表同時允許該頁的新增操作。
    let denied=send(app.clone(),"/usr/usr1001/rat/create-account",Some(&format!("username=pageonly&password=pageonly-password&email=pageonly%40example.test&pet=on&csrf={csrf}")),Some(&reader)).await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_user WHERE user_acnt='pageonly'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) SELECT id,'analytics-accounts-create','allow',now() FROM uac_user WHERE user_acnt='reader'").execute(&pool).await.unwrap();
    let created=send(app.clone(),"/usr/usr1001/rat/create-account",Some(&format!("username=delegated&password=delegated-password&email=delegated%40example.test&pet=on&csrf={csrf}")),Some(&reader)).await;
    assert_eq!(created.status(), StatusCode::SEE_OTHER);
    sqlx::query("UPDATE uac_user_acl SET acl_filter='deny' WHERE acl_id='analytics-accounts' AND user_id=(SELECT id FROM uac_user WHERE user_acnt='reader')").execute(&pool).await.unwrap();
    assert_eq!(
        send(app.clone(), "/usr/usr1001/index", None, Some(&reader))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(send(app.clone(),"/usr/usr1001/rat/create-account",Some(&format!("username=denied&password=denied-password&email=denied%40example.test&pet=on&csrf={csrf}")),Some(&reader)).await.status(),StatusCode::FORBIDDEN);
    // 頁面權限來自角色與存取控制清單，與來源授權分開判斷。
    sqlx::query("DELETE FROM uac_role_acl WHERE role_id='analytics-viewer' AND acl_id='analytics-dashboard'").execute(&pool).await.unwrap();
    assert_eq!(
        send(app.clone(), "/rpt/rpt1001/index", None, Some(&reader))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(
            app.clone(),
            "/rpt/rpt1001/rat/read-summary/desktop_pet",
            None,
            Some(&reader)
        )
        .await
        .status(),
        StatusCode::OK
    );
    sqlx::query("INSERT INTO uac_role_acl(role_id,acl_id,created_at) VALUES('analytics-viewer','analytics-dashboard',now())").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) SELECT id,'analytics-dashboard','deny',now() FROM uac_user WHERE user_acnt='reader'").execute(&pool).await.unwrap();
    assert_eq!(
        send(app.clone(), "/rpt/rpt1001/index", None, Some(&reader))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE uac_user SET user_status='disabled' WHERE user_acnt='reader'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        send(
            app.clone(),
            "/rpt/rpt1001/rat/read-summary/desktop_pet",
            None,
            Some(&reader)
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let rejected:i64=sqlx::query_scalar("SELECT count(*) FROM analytics_account_audit WHERE action='create_viewer_rejected' AND result='409'").fetch_one(&pool).await.unwrap();
    assert_eq!(rejected, 2);
    // 使用者個別拒絕設定也能扣除管理者預設擁有的來源權限。
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,'analytics-chat','deny',now())").bind(&admin).execute(&pool).await.unwrap();
    assert_eq!(
        send(
            app.clone(),
            "/rpt/rpt1001/rat/read-summary/web_chat",
            None,
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM analytics_account_audit WHERE actor_id=$1 AND action='create_viewer'",
    )
    .bind(admin)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit, 1);
}
