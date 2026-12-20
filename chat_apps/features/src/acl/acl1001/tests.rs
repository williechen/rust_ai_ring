use crate::common::admin_web::AdminPolicy;
use crate::sso::sso1001::{api_service, sql_service::SqliteAdminAuth};
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use tower::ServiceExt;

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_006_admin_reads_permission_catalog_and_revocation_is_immediate(
    pool: sqlx::SqlitePool,
) {
    api_service::initialize(&SqliteAdminAuth(pool.clone()))
        .await
        .unwrap();
    let id: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_user SET is_init_pd=0 WHERE id=?")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let raw = "b".repeat(64);
    sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('permission-catalog-session',?,?,0,unixepoch()+1800)")
        .bind(&id).bind(shared::auth::token_digest(&raw)).execute(&pool).await.unwrap();

    let app = super::api_router::routes(
        super::sql_service::SqlitePermissionCatalog(pool.clone()),
        AdminPolicy::load().unwrap(),
    )
    .merge(crate::sam::sam1001::api_router::routes(
        pool.clone(),
        AdminPolicy::load().unwrap(),
    ));
    let entry = || {
        Request::get("/admin/roles")
            .header("cookie", format!("chat_admin_session={raw}"))
            .body(Body::empty())
            .unwrap()
    };
    let listed = app.clone().oneshot(entry()).await.unwrap();
    assert_eq!(listed.status(), StatusCode::OK);
    let listed = String::from_utf8(
        to_bytes(listed.into_body(), 128 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(listed.contains("href=\"/admin/permissions\""));
    let guest = app
        .clone()
        .oneshot(
            Request::get("/admin/permissions")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(guest.status(), StatusCode::SEE_OTHER);
    assert_eq!(guest.headers()[header::LOCATION], "/admin/login");
    let request = || {
        Request::get("/admin/permissions")
            .header("cookie", format!("chat_admin_session={raw}"))
            .body(Body::empty())
            .unwrap()
    };
    let ok = app.clone().oneshot(request()).await.unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let markup =
        String::from_utf8(to_bytes(ok.into_body(), 128 * 1024).await.unwrap().to_vec()).unwrap();
    assert!(markup.contains("管理角色"));
    assert!(markup.contains("查詢管理角色"));
    let filtered = app
        .clone()
        .oneshot(
            Request::get("/admin/permissions?q=%2FADMIN%2FROLES")
                .header("cookie", format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(filtered.status(), StatusCode::OK);
    let filtered = to_bytes(filtered.into_body(), 128 * 1024).await.unwrap();
    let filtered = String::from_utf8_lossy(&filtered);
    assert!(filtered.contains("<td>/admin/roles</td>"));
    assert!(!filtered.contains("查詢管理角色"));
    assert!(!filtered.contains("<td>/admin/permissions</td>"));
    sqlx::query("DELETE FROM uac_role_acl WHERE role_id='chat-admin' AND acl_id='chat-admin-permissions-read'")
        .execute(&pool).await.unwrap();
    let listed = app.clone().oneshot(entry()).await.unwrap();
    let listed = String::from_utf8(
        to_bytes(listed.into_body(), 128 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(!listed.contains("href=\"/admin/permissions\""));
    let refused = app
        .oneshot(
            Request::get("/admin/permissions?q=%2FADMIN%2FROLES")
                .header("cookie", format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(!refused.headers().contains_key(header::SET_COOKIE));
    let markup = String::from_utf8(
        to_bytes(refused.into_body(), 16 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(!markup.contains("查詢管理角色"));
}

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_007_admin_reads_role_permission_grants(pool: sqlx::SqlitePool) {
    api_service::initialize(&SqliteAdminAuth(pool.clone()))
        .await
        .unwrap();
    let id: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_user SET is_init_pd=0 WHERE id=?")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let raw = "d".repeat(64);
    sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('role-grants-session',?,?,0,unixepoch()+1800)")
        .bind(&id).bind(shared::auth::token_digest(&raw)).execute(&pool).await.unwrap();
    let app = super::api_router::routes(
        super::sql_service::SqlitePermissionCatalog(pool.clone()),
        AdminPolicy::load().unwrap(),
    )
    .merge(crate::sam::sam1001::api_router::routes(
        pool.clone(),
        AdminPolicy::load().unwrap(),
    ));
    let request = || {
        Request::get("/admin/role-permissions?role=%E7%AE%A1%E7%90%86%E5%93%A1")
            .header("cookie", format!("chat_admin_session={raw}"))
            .body(Body::empty())
            .unwrap()
    };
    let roles = app
        .clone()
        .oneshot(
            Request::get("/admin/roles")
                .header("cookie", format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(roles.status(), StatusCode::OK);
    assert!(
        String::from_utf8_lossy(&to_bytes(roles.into_body(), 128 * 1024).await.unwrap())
            .contains("action=\"/admin/role-permissions\"")
    );
    assert_eq!(
        app.clone()
            .oneshot(
                Request::get("/admin/role-permissions?role=%E7%AE%A1%E7%90%86%E5%93%A1")
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .unwrap()
            .status(),
        StatusCode::SEE_OTHER
    );
    let response = app.clone().oneshot(request()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let html = String::from_utf8_lossy(&to_bytes(response.into_body(), 128 * 1024).await.unwrap())
        .to_string();
    assert!(html.contains("管理員"));
    assert!(html.contains("查詢管理角色"));
    assert_eq!(
        app.clone()
            .oneshot(
                Request::get("/admin/role-permissions?role=missing")
                    .header("cookie", format!("chat_admin_session={raw}"))
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    sqlx::query("DELETE FROM uac_role_acl WHERE role_id='chat-admin' AND acl_id='chat-admin-permissions-read'")
        .execute(&pool).await.unwrap();
    let refused = app.clone().oneshot(request()).await.unwrap();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(!refused.headers().contains_key(header::SET_COOKIE));
    assert_eq!(
        app.oneshot(
            Request::get("/admin/role-permissions?role=missing")
                .header("cookie", format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap()
        )
        .await
        .unwrap()
        .status(),
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn acl1001_integration_009_reads_only_selected_role_members(pool: sqlx::SqlitePool) {
    api_service::initialize(&SqliteAdminAuth(pool.clone()))
        .await
        .unwrap();
    let id: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='admin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE uac_user SET is_init_pd=0 WHERE id=?")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    let raw = "c".repeat(64);
    sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('role-members-session',?,?,0,unixepoch()+1800)")
        .bind(&id).bind(shared::auth::token_digest(&raw)).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at) VALUES('empty-role','未指派角色','active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
        .execute(&pool).await.unwrap();

    let app = super::api_router::routes(
        super::sql_service::SqlitePermissionCatalog(pool.clone()),
        AdminPolicy::load().unwrap(),
    )
    .merge(crate::sam::sam1001::api_router::routes(
        pool.clone(),
        AdminPolicy::load().unwrap(),
    ));
    let request = |uri| {
        Request::get(uri)
            .header("cookie", format!("chat_admin_session={raw}"))
            .body(Body::empty())
            .unwrap()
    };
    let list = app.clone().oneshot(request("/admin/roles")).await.unwrap();
    let html = to_bytes(list.into_body(), 128 * 1024).await.unwrap();
    assert!(String::from_utf8_lossy(&html).contains("action=\"/admin/role-members\""));
    let roster = "/admin/role-members?role=chat-admin";
    let anonymous = app
        .clone()
        .oneshot(Request::get(roster).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(anonymous.status(), StatusCode::SEE_OTHER);
    let current = app.clone().oneshot(request(roster)).await.unwrap();
    assert_eq!(current.status(), StatusCode::OK);
    let html = to_bytes(current.into_body(), 128 * 1024).await.unwrap();
    let html = String::from_utf8_lossy(&html);
    assert!(html.contains("<li>admin</li>"));
    assert!(!html.contains("admin@localhost.invalid"));
    let empty = app
        .clone()
        .oneshot(request("/admin/role-members?role=empty-role"))
        .await
        .unwrap();
    assert_eq!(empty.status(), StatusCode::OK);
    let html = to_bytes(empty.into_body(), 128 * 1024).await.unwrap();
    let html = String::from_utf8_lossy(&html);
    assert!(html.contains("此角色尚無指派帳號"));
    assert!(!html.contains("<li>admin</li>"));
    assert_eq!(
        app.clone()
            .oneshot(request("/admin/role-members?role=missing"))
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    sqlx::query(
        "DELETE FROM uac_role_acl WHERE role_id='chat-admin' AND acl_id='chat-admin-members-read'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let refused = app.oneshot(request(roster)).await.unwrap();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(!refused.headers().contains_key(header::SET_COOKIE));
}
