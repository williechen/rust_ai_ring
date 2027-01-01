#![cfg(feature = "postgres-integration")]
mod support;
use analytics_features::evi::evi1001::api_router::ingestion::IngestState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use analytics_features::sso::sso1001::api_router::bootstrap;
use axum::http::StatusCode;
use axum::http::header;
use sha2::Digest;
use sha2::Sha256;
use std::sync::Arc;
use support::http::body_text;
use support::http::response_cookie;
use support::http::send;

async fn fixture(pool: &sqlx::PgPool) -> (axum::Router, String, String) {
    let id = bootstrap::initialize(pool, "final-password".into())
        .await
        .unwrap();
    sqlx::query("INSERT INTO uac_user_role(user_id,role_id,created_at) VALUES($1,'analytics-admin',now()) ON CONFLICT DO NOTHING").bind(&id).execute(pool).await.unwrap();
    let app = analytics_features::routes(IngestState {
        pool: pool.clone(),
        tokens: Arc::new(IngestTokens {
            chat: "chat-fixture".into(),
            pet: "pet-fixture".into(),
        }),
    });
    let response = send(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=final-password"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(response.headers()[header::LOCATION], "/sso/sso1002/index");
    (app, response_cookie(&response), id)
}

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_002_role_page_follows_session_and_current_read_grant(
    pool: sqlx::PgPool,
) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_login_session SET restricted=FALSE WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        send(app.clone(), "/acl/acl1001/roles", None, None)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let visible = send(app.clone(), "/acl/acl1001/roles", None, Some(&cookie)).await;
    assert_eq!(visible.status(), StatusCode::OK);
    let html = body_text(visible).await;
    assert!(html.contains("system_admin"));
    assert!(html.contains("href=\"/acl/acl1001/roles\""));
    sqlx::query("DELETE FROM uac_role_acl WHERE role_id='analytics-admin' AND acl_id='analytics-roles-read'")
        .execute(&pool).await.unwrap();
    assert_eq!(
        send(app, "/acl/acl1001/roles", None, Some(&cookie))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_003_admin_creates_role_from_role_page(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_login_session SET restricted=FALSE WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let raw = cookie.strip_prefix("analytics_session=").unwrap();
    let csrf = shared::auth::token_digest(&format!("create-role:{raw}"));
    let form = format!("name=reviewer&csrf={csrf}");
    assert_eq!(
        send(
            app.clone(),
            "/acl/acl1001/rat/create-role",
            Some(&form),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM uac_role WHERE role_name='reviewer'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        send(
            app.clone(),
            "/acl/acl1001/rat/create-role",
            Some(&form),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    sqlx::query("DELETE FROM uac_role_acl WHERE role_id='analytics-admin' AND acl_id='analytics-roles-create'")
        .execute(&pool).await.unwrap();
    assert_eq!(
        send(
            app,
            "/acl/acl1001/rat/create-role",
            Some(&format!("name=denied&csrf={csrf}")),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM uac_role WHERE role_name='denied'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_004_admin_renames_custom_role_with_current_grant(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_login_session SET restricted=FALSE WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at) VALUES('custom-role','old-role','active',now(),now())").execute(&pool).await.unwrap();
    let raw = cookie.strip_prefix("analytics_session=").unwrap();
    let csrf = shared::auth::token_digest(&format!("rename-role:{raw}"));
    let rename = |from: &str, name: &str| format!("from={from}&name={name}&csrf={csrf}");
    assert_eq!(
        send(
            app.clone(),
            "/acl/acl1001/rat/update-role-name",
            Some(&rename("old-role", "new-role")),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    let name: String = sqlx::query_scalar("SELECT role_name FROM uac_role WHERE id='custom-role'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "new-role");
    assert_eq!(
        send(
            app.clone(),
            "/acl/acl1001/rat/update-role-name",
            Some(&rename("new-role", "system_admin")),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        send(
            app.clone(),
            "/acl/acl1001/rat/update-role-name",
            Some(&rename("system_admin", "renamed-admin")),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("DELETE FROM uac_role_acl WHERE role_id='analytics-admin' AND acl_id='analytics-roles-update'").execute(&pool).await.unwrap();
    assert_eq!(
        send(
            app,
            "/acl/acl1001/rat/update-role-name",
            Some(&rename("new-role", "denied")),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let name: String = sqlx::query_scalar("SELECT role_name FROM uac_role WHERE id='custom-role'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "new-role");
}

#[sqlx::test(migrations = "./migrations")]
async fn page_drives_category_and_actions_do_not_grant_pages(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("DELETE FROM uac_user_role WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,'analytics-password','allow',now())").bind(&id).execute(&pool).await.unwrap();
    let response = send(app.clone(), "/sso/sso1002/index", None, Some(&cookie)).await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = body_text(response).await;
    assert!(
        html.contains("data-acl-category=\"analytics-members\""),
        "page-only must display category"
    );
    assert!(html.contains("data-acl-page=\"analytics-password\""));
    assert!(!html.contains("data-acl-action=\"analytics-password-update\""));
    assert!(
        !html.contains("action=\"/sso/sso1002/rat/update-password\""),
        "no update => no form"
    );
    assert!(!html.contains("data-acl-category=\"analytics-info\""));
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,'analytics-password-update','allow',now())").bind(&id).execute(&pool).await.unwrap();
    let html = body_text(send(app.clone(), "/sso/sso1002/index", None, Some(&cookie)).await).await;
    assert!(!html.contains("data-acl-action=\"analytics-password-update\""));
    assert!(html.contains("action=\"/sso/sso1002/rat/update-password\""));
    sqlx::query("UPDATE uac_user_acl SET acl_filter='deny' WHERE user_id=$1 AND acl_id='analytics-password'").bind(&id).execute(&pool).await.unwrap();
    assert_eq!(
        send(app.clone(), "/sso/sso1002/index", None, Some(&cookie))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let nav = body_text(
        send(
            app.clone(),
            "/acl/acl1001/rat/list-navigation",
            None,
            Some(&cookie),
        )
        .await,
    )
    .await;
    assert!(!nav.contains("data-acl-page=\"analytics-password\""));
    assert!(!nav.contains("data-acl-category=\"analytics-members\""));
    assert!(!nav.contains("data-acl-action=\"analytics-password-update\""));
    assert_eq!(
        send(app, "/rpt/rpt1001/index", None, Some(&cookie))
            .await
            .status(),
        StatusCode::SEE_OTHER,
        "mandatory change cannot be bypassed by missing grants"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn deny_beats_roles_and_removing_override_restores_default(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,'analytics-password-update','deny',now())").bind(&id).execute(&pool).await.unwrap();
    let before: (String, bool) =
        sqlx::query_as("SELECT user_pd,is_init_pd FROM uac_user WHERE id=$1")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let raw = cookie.strip_prefix("analytics_session=").unwrap();
    let csrf: String = Sha256::digest(format!("change-password:{raw}").as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let form = format!(
        "current_password=final-password&new_password=changed-password&confirm_password=changed-password&email=admin%40example.test&csrf={csrf}"
    );
    assert_eq!(
        send(
            app.clone(),
            "/sso/sso1002/rat/update-password",
            Some(&form),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let after: (String, bool) =
        sqlx::query_as("SELECT user_pd,is_init_pd FROM uac_user WHERE id=$1")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    sqlx::query("DELETE FROM uac_user_acl WHERE user_id=$1 AND acl_id='analytics-password-update'")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        send(
            app.clone(),
            "/sso/sso1002/rat/update-password",
            Some(&form),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    let login = send(
        app.clone(),
        "/sso/sso1001/rat/create-session",
        Some("username=admin&password=changed-password"),
        None,
    )
    .await;
    assert_eq!(login.headers()[header::LOCATION], "/rpt/rpt1001/index");
    assert_eq!(
        send(app, "/sso/sso1002/index", None, Some(&cookie))
            .await
            .status(),
        StatusCode::UNAUTHORIZED,
        "all old sessions revoked"
    );
}

#[sqlx::test(migrations = false)]
async fn upgrade_from_exact_f6_migrations_preserves_checksums_and_deny(pool: sqlx::PgPool) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let dir = std::env::temp_dir().join(format!("day45-upgrade-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    for entry in std::fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if path.extension().is_some_and(|x| x == "sql") && name < "20261031120000" {
            let target = dir.join(path.file_name().unwrap());
            if name == "20261031074500_viewer_access.sql" {
                std::fs::write(
                    target,
                    exact_historical_fixture(
                        include_bytes!("fixtures/f6_viewer_access.sql"),
                        "18bafe5e99988bbaa627f542f292a568d8119d69a5934c20fec214f2f955c657",
                    ),
                )
                .unwrap();
            } else {
                std::fs::copy(&path, target).unwrap();
            }
        }
    }
    let old = sqlx::migrate::Migrator::new(dir.as_path()).await.unwrap();
    old.run(&pool).await.unwrap();
    let checksums: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version,checksum FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(checksums.len(), 7);
    for id in ["initial-allow", "initial-deny"] {
        sqlx::query("INSERT INTO uac_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES($1,$1,'fixture-hash',$1||'@example.test',$1,'active',TRUE,now(),now())").bind(id).execute(&pool).await.unwrap();
    }
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES('initial-deny','analytics-password-update','deny',now())").execute(&pool).await.unwrap();
    let new = sqlx::migrate::Migrator::new(root.as_path()).await.unwrap();
    new.run(&pool).await.unwrap();
    new.run(&pool).await.unwrap();
    for (version, checksum) in checksums {
        let actual: Vec<u8> =
            sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version=$1")
                .bind(version)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(actual, checksum);
    }
    let grants:Vec<(String,String)>=sqlx::query_as("SELECT user_id,acl_filter FROM uac_user_acl WHERE acl_id='analytics-password-update' ORDER BY user_id").fetch_all(&pool).await.unwrap();
    assert_eq!(
        grants,
        vec![
            ("initial-allow".into(), "allow".into()),
            ("initial-deny".into(), "deny".into())
        ]
    );
    let viewer_update:i64=sqlx::query_scalar("SELECT count(*) FROM uac_role_acl WHERE role_id='analytics-viewer' AND acl_id='analytics-password-update'").fetch_one(&pool).await.unwrap();
    assert_eq!(viewer_update, 0);
    let definitions:(i64,i64)=sqlx::query_as("SELECT count(*) FILTER(WHERE acl_category='page'),count(*) FILTER(WHERE acl_category='action') FROM uac_acl").fetch_one(&pool).await.unwrap();
    // 保留原來 12 個頁面與 48 個動作，再單獨確認新來源樹只有一頁、三項授權。
    assert_eq!(definitions, (13, 51));
    let original:(i64,i64)=sqlx::query_as(
        "SELECT count(*) FILTER(WHERE acl_category='page'),count(*) FILTER(WHERE acl_category='action') FROM uac_acl WHERE id <> 'analytics-source-registry' AND acl_parent_id IS DISTINCT FROM 'analytics-source-registry'"
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(original, (12, 48));
    let source_grants:Vec<(String,String)>=sqlx::query_as(
        "SELECT a.acl_category,a.acl_path FROM uac_role_acl g JOIN uac_acl a ON a.id=g.acl_id WHERE g.role_id='analytics-admin' AND (a.id='analytics-source-registry' OR a.acl_parent_id='analytics-source-registry') ORDER BY a.acl_category,a.acl_path"
    ).fetch_all(&pool).await.unwrap();
    assert_eq!(
        source_grants,
        vec![
            ("action".into(), "create".into()),
            ("action".into(), "read".into()),
            ("action".into(), "read-all".into()),
            ("page".into(), "/sdm/sdm1001/index".into()),
        ]
    );
    let grants:i64=sqlx::query_scalar("SELECT count(*) FROM uac_role_acl WHERE role_id='analytics-admin' AND (acl_id IN('analytics-roles','analytics-acls') OR acl_id IN(SELECT id FROM uac_acl WHERE acl_parent_id IN('analytics-roles','analytics-acls')))").fetch_one(&pool).await.unwrap();
    assert_eq!(grants, 10);
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn active_role_union_personal_override_and_definition_state(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("DELETE FROM uac_user_role WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    for role in ["page-role", "action-role"] {
        sqlx::query("INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at) VALUES($1,$1,'active',now(),now())").bind(role).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO uac_user_role(user_id,role_id,created_at) VALUES($1,$2,now())")
            .bind(&id)
            .bind(role)
            .execute(&pool)
            .await
            .unwrap();
    }
    for (role, acl) in [
        ("page-role", "analytics-password"),
        ("action-role", "analytics-password-update"),
    ] {
        sqlx::query("INSERT INTO uac_role_acl(role_id,acl_id,created_at) VALUES($1,$2,now())")
            .bind(role)
            .bind(acl)
            .execute(&pool)
            .await
            .unwrap();
    }
    let html = body_text(send(app.clone(), "/sso/sso1002/index", None, Some(&cookie)).await).await;
    assert!(html.contains("action=\"/sso/sso1002/rat/update-password\""));
    sqlx::query("UPDATE uac_role SET role_status='inactive' WHERE id='action-role'")
        .execute(&pool)
        .await
        .unwrap();
    let html = body_text(send(app.clone(), "/sso/sso1002/index", None, Some(&cookie)).await).await;
    assert!(!html.contains("action=\"/sso/sso1002/rat/update-password\""));
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,'analytics-password-update','allow',now())").bind(&id).execute(&pool).await.unwrap();
    let html = body_text(send(app.clone(), "/sso/sso1002/index", None, Some(&cookie)).await).await;
    assert!(html.contains("action=\"/sso/sso1002/rat/update-password\""));
    sqlx::query("UPDATE uac_acl SET acl_status='inactive' WHERE id='analytics-password-update'")
        .execute(&pool)
        .await
        .unwrap();
    let html = body_text(send(app.clone(), "/sso/sso1002/index", None, Some(&cookie)).await).await;
    assert!(!html.contains("action=\"/sso/sso1002/rat/update-password\""));
}

#[sqlx::test(migrations = "./migrations")]
async fn restart_does_not_restore_revoked_role_and_tree_escapes_labels(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("DELETE FROM uac_user_role WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    bootstrap::ensure_default(&pool).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM uac_user_role WHERE user_id=$1")
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query("INSERT INTO uac_user_acl(user_id,acl_id,acl_filter,created_at) VALUES($1,'analytics-password','allow',now())").bind(&id).execute(&pool).await.unwrap();
    sqlx::query(
        "UPDATE uac_acl SET acl_name='<script>alert(1)</script>' WHERE id='analytics-password'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let html =
        body_text(send(app, "/acl/acl1001/rat/list-navigation", None, Some(&cookie)).await).await;
    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;"));
}

#[sqlx::test(migrations = false)]
async fn database_with_edited_28_checksum_is_not_silently_rewritten(pool: sqlx::PgPool) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let dir = std::env::temp_dir().join(format!("day45-edited-ledger-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    for entry in std::fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if path.extension().is_some_and(|e| e == "sql") && name < "20261031180000" {
            let target = dir.join(path.file_name().unwrap());
            if name == "20261031074500_viewer_access.sql" {
                std::fs::write(
                    target,
                    exact_historical_fixture(
                        include_bytes!("fixtures/28b71b6_viewer_access.sql"),
                        "63f383b886ab1d9d2c09bcce472396c5b1f2f49c2f7c5ff57b587db807c900ec",
                    ),
                )
                .unwrap();
            } else {
                std::fs::copy(&path, target).unwrap();
            }
        }
    }
    sqlx::migrate::Migrator::new(dir.as_path())
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    let before: Vec<u8> =
        sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version=20261031074500")
            .fetch_one(&pool)
            .await
            .unwrap();
    let error = sqlx::migrate::Migrator::new(root.as_path())
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        sqlx::migrate::MigrateError::VersionMismatch(20261031074500)
    ));
    let after: Vec<u8> =
        sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version=20261031074500")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    std::fs::remove_dir_all(dir).unwrap();
}

// 兩份既有 SQL 檔案原本沒有結尾換行，測試資料只容許額外的一個換行。
// 其餘位元組仍以 SHA256 精確校驗，不能掩蓋遷移內容變更。
fn exact_historical_fixture(input: &[u8], expected: &str) -> Vec<u8> {
    let bytes = input.strip_suffix(b"\n").unwrap_or(input);
    let hash: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(hash, expected, "historical migration fixture bytes changed");
    bytes.to_vec()
}

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_005_permission_catalog_requires_page_and_read(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    let response = send(app.clone(), "/acl/acl1001/permissions", None, Some(&cookie)).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_login_session SET restricted=FALSE WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        send(app.clone(), "/acl/acl1001/permissions", None, None)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let nav = send(
        app.clone(),
        "/acl/acl1001/rat/list-navigation",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(nav.status(), StatusCode::OK);
    assert!(
        body_text(nav)
            .await
            .contains("href=\"/acl/acl1001/permissions\"")
    );
    let allowed = send(app.clone(), "/acl/acl1001/permissions", None, Some(&cookie)).await;
    assert_eq!(allowed.status(), StatusCode::OK);
    let contents = body_text(allowed).await;
    assert!(contents.contains("角色管理"));
    assert!(contents.contains("/acl/acl1001/roles"));
    let filtered = send(
        app.clone(),
        "/acl/acl1001/permissions?q=%2FROLES%2FINDEX",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(filtered.status(), StatusCode::OK);
    let filtered = body_text(filtered).await;
    assert!(filtered.contains("角色管理"));
    assert!(!filtered.contains("<td>/acls/index</td>"));
    sqlx::query(
        "DELETE FROM uac_role_acl WHERE role_id='analytics-admin' AND acl_id='analytics-acls-read'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let refused = send(
        app,
        "/acl/acl1001/permissions?q=%2FROLES%2FINDEX",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(refused.headers().get(header::SET_COOKIE).is_none());
    assert!(!body_text(refused).await.contains("/acl/acl1001/roles"));
}

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_008_admin_reads_role_permission_grants(pool: sqlx::PgPool) {
    let (app, cookie, id) = fixture(&pool).await;
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_login_session SET restricted=FALSE WHERE user_id=$1")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let roles = send(app.clone(), "/acl/acl1001/roles", None, Some(&cookie)).await;
    assert_eq!(roles.status(), StatusCode::OK);
    assert!(
        body_text(roles)
            .await
            .contains("action=\"/acl/acl1001/roles/permissions\"")
    );
    assert_eq!(
        send(
            app.clone(),
            "/acl/acl1001/roles/permissions?role=system_admin",
            None,
            None
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let allowed = send(
        app.clone(),
        "/acl/acl1001/roles/permissions?role=system_admin",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(allowed.status(), StatusCode::OK);
    let html = body_text(allowed).await;
    assert!(html.contains("system_admin"));
    assert!(html.contains("角色管理"));
    assert_eq!(
        send(
            app.clone(),
            "/acl/acl1001/roles/permissions?role=missing",
            None,
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    sqlx::query(
        "DELETE FROM uac_role_acl WHERE role_id='analytics-admin' AND acl_id='analytics-acls-read'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let denied = send(
        app.clone(),
        "/acl/acl1001/roles/permissions?role=system_admin",
        None,
        Some(&cookie),
    )
    .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert!(denied.headers().get(header::SET_COOKIE).is_none());
    assert_eq!(
        send(
            app,
            "/acl/acl1001/roles/permissions?role=missing",
            None,
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
}
