use crate::common::admin_web::{self, AdminPolicy};
use axum::{
    Form, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
};

use serde::Deserialize;

#[derive(Deserialize)]
pub(in crate::acl::acl1001) struct CreateForm {
    name: String,
    csrf: String,
}
#[derive(Deserialize)]
pub(in crate::acl::acl1001) struct RenameForm {
    from: String,
    name: String,
    csrf: String,
}

#[derive(Clone)]
pub(in crate::acl::acl1001) struct RoleState(AdminPolicy, sqlx::SqlitePool);

pub(crate) fn routes(pool: sqlx::SqlitePool, policy: AdminPolicy) -> Router {
    crate::acl::acl1001::web_router::roles::routes().with_state(RoleState(policy, pool))
}

pub(in crate::acl::acl1001) async fn list(
    State(RoleState(policy, pool)): State<RoleState>,
    headers: HeaderMap,
) -> Response {
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    let digest = shared::auth::token_digest(&raw);
    match crate::acl::acl1001::api_service::roles::list_roles(
        &crate::acl::acl1001::sql_service::roles::SqliteRoles(pool),
        &digest,
        policy.idle_seconds,
    )
    .await
    {
        Ok(crate::acl::acl1001::sql_mapper::roles::Roles::SignedOut) => {
            admin_web::redirect("/sso/sso1001/index")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::Roles::PasswordRequired) => {
            admin_web::redirect("/sso/sso1002/index")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::Roles::Forbidden) => {
            admin_web::notice(StatusCode::FORBIDDEN, "無權讀取管理角色")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::Roles::Visible(
            rows,
            seconds,
            can_create,
            can_update,
            can_read_permissions,
            can_read_members,
        )) => {
            let mut response = crate::acl::acl1001::web_ui::roles::roles(
                &raw,
                rows,
                can_create,
                can_update,
                can_read_permissions,
                can_read_members,
            );
            policy.set_cookie(&mut response, &raw, seconds);
            response
        }
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取管理角色"),
    }
}

pub(in crate::acl::acl1001) async fn rename(
    State(RoleState(policy, pool)): State<RoleState>,
    headers: HeaderMap,
    Form(form): Form<RenameForm>,
) -> Response {
    if !policy.trusted_origin(&headers) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認改名要求來源");
    }
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    if !admin_web::csrf_valid(&admin_web::csrf("rename-role", &raw), &form.csrf) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認改名要求");
    }
    let digest = shared::auth::token_digest(&raw);
    match crate::acl::acl1001::api_service::roles::rename_role(
        &crate::acl::acl1001::sql_service::roles::SqliteRoles(pool),
        &digest,
        &form.from,
        &form.name,
    )
    .await
    {
        Ok(crate::acl::acl1001::sql_mapper::roles::RenameRole::Renamed) => {
            telemetry::business_event("chat", "admin_role_rename", "renamed");
            admin_web::redirect("/acl/acl1001/roles")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::RenameRole::Duplicate) => {
            admin_web::notice(StatusCode::CONFLICT, "角色名稱已存在")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::RenameRole::Invalid) => {
            admin_web::notice(StatusCode::BAD_REQUEST, "角色名稱無效")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::RenameRole::Missing) => {
            admin_web::notice(StatusCode::NOT_FOUND, "找不到角色")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::RenameRole::SignedOut) => {
            admin_web::redirect("/sso/sso1001/index")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::RenameRole::Forbidden) => {
            admin_web::notice(StatusCode::FORBIDDEN, "無權修改管理角色")
        }
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "未能修改管理角色"),
    }
}

pub(in crate::acl::acl1001) async fn create(
    State(RoleState(policy, pool)): State<RoleState>,
    headers: HeaderMap,
    Form(form): Form<CreateForm>,
) -> Response {
    if !policy.trusted_origin(&headers) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認建立要求來源");
    }
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    if !admin_web::csrf_valid(&admin_web::csrf("create-role", &raw), &form.csrf) {
        return admin_web::notice(StatusCode::FORBIDDEN, "無法確認建立要求");
    }
    let digest = shared::auth::token_digest(&raw);
    match crate::acl::acl1001::api_service::roles::create_role(
        &crate::acl::acl1001::sql_service::roles::SqliteRoles(pool),
        &digest,
        &form.name,
    )
    .await
    {
        Ok(crate::acl::acl1001::sql_mapper::roles::CreateRole::Created) => {
            telemetry::business_event("chat", "admin_role_create", "created");
            admin_web::redirect("/acl/acl1001/roles")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::CreateRole::Duplicate) => {
            admin_web::notice(StatusCode::CONFLICT, "角色名稱已存在")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::CreateRole::Invalid) => {
            admin_web::notice(StatusCode::BAD_REQUEST, "角色名稱無效")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::CreateRole::SignedOut) => {
            admin_web::redirect("/sso/sso1001/index")
        }
        Ok(crate::acl::acl1001::sql_mapper::roles::CreateRole::Forbidden) => {
            admin_web::notice(StatusCode::FORBIDDEN, "無權建立管理角色")
        }
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "未能建立管理角色"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sso::sso1001::{api_service, sql_service::SqliteAdminAuth};
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;

    #[sqlx::test(migrations = "./migrations")]
    async fn sam1001_integration_002_role_page_requires_admin_cookie_and_read_grant(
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
        let raw = "e".repeat(64);
        sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('role-route-session',?,?,0,unixepoch()+1800)")
            .bind(&id).bind(shared::auth::token_digest(&raw)).execute(&pool).await.unwrap();
        let policy = AdminPolicy::load().unwrap();
        let app = axum::Router::new()
            .nest("/acl/acl1001", routes(pool.clone(), policy.clone()))
            .nest(
                "/mbr/mbr1001",
                crate::mbr::mbr1001::api_router::routes(pool.clone(), policy),
            );
        let guest = app
            .clone()
            .oneshot(
                Request::get("/acl/acl1001/roles")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(guest.status(), StatusCode::SEE_OTHER);
        let request = || {
            Request::get("/acl/acl1001/roles")
                .header("cookie", format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap()
        };
        let entry = app
            .clone()
            .oneshot(
                Request::get("/mbr/mbr1001/index")
                    .header("cookie", format!("chat_admin_session={raw}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(entry.status(), StatusCode::OK);
        let entry_html = to_bytes(entry.into_body(), 100_000).await.unwrap();
        assert!(String::from_utf8_lossy(&entry_html).contains("href=\"/acl/acl1001/roles\""));
        let visible = app.clone().oneshot(request()).await.unwrap();
        assert_eq!(visible.status(), StatusCode::OK);
        let html = to_bytes(visible.into_body(), 100_000).await.unwrap();
        assert!(String::from_utf8_lossy(&html).contains("管理員"));
        sqlx::query("DELETE FROM uac_role_acl WHERE role_id='chat-admin' AND acl_id='chat-admin-roles-read'")
            .execute(&pool).await.unwrap();
        assert_eq!(
            app.oneshot(request()).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn sam1001_integration_003_admin_creates_role_from_role_page(pool: sqlx::SqlitePool) {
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
        let raw = "f".repeat(64);
        sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('role-create-session',?,?,0,unixepoch()+1800)")
            .bind(&id).bind(shared::auth::token_digest(&raw)).execute(&pool).await.unwrap();
        let app = axum::Router::new().nest(
            "/acl/acl1001",
            routes(pool.clone(), AdminPolicy::load().unwrap()),
        );

        let form = format!(
            "name=%E7%B7%A8%E8%BC%AF%E8%80%85&csrf={}",
            admin_web::csrf("create-role", &raw)
        );
        let request = || {
            Request::post("/acl/acl1001/rat/create-role")
                .header("cookie", format!("chat_admin_session={raw}"))
                .header("origin", "http://127.0.0.1:3000")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form.clone()))
                .unwrap()
        };
        assert_eq!(
            app.clone().oneshot(request()).await.unwrap().status(),
            StatusCode::SEE_OTHER
        );
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM uac_role WHERE role_name='編輯者'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            app.clone().oneshot(request()).await.unwrap().status(),
            StatusCode::CONFLICT
        );
        sqlx::query("DELETE FROM uac_role_acl WHERE role_id='chat-admin' AND acl_id='chat-admin-roles-create'")
            .execute(&pool).await.unwrap();
        assert_eq!(
            app.oneshot(
                Request::post("/acl/acl1001/rat/create-role")
                    .header("cookie", format!("chat_admin_session={raw}"))
                    .header("origin", "http://127.0.0.1:3000")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(format!(
                        "name=%E5%AF%A9%E6%A0%B8%E8%80%85&csrf={}",
                        admin_web::csrf("create-role", &raw)
                    )))
                    .unwrap()
            )
            .await
            .unwrap()
            .status(),
            StatusCode::FORBIDDEN
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn sam1001_integration_004_admin_renames_custom_role_with_current_grant(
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
        let raw = "a".repeat(64);
        sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('role-rename-session',?,?,0,unixepoch()+1800)")
            .bind(&id).bind(shared::auth::token_digest(&raw)).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at) VALUES('custom-role','原角色','active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        let app = axum::Router::new().nest(
            "/acl/acl1001",
            routes(pool.clone(), AdminPolicy::load().unwrap()),
        );
        sqlx::query("INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at) VALUES('other-role','system-admin','active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        let send = |old: &str, new: &str| {
            let body = format!(
                "from={old}&name={new}&csrf={}",
                admin_web::csrf("rename-role", &raw)
            );
            Request::post("/acl/acl1001/rat/update-role-name")
                .header("cookie", format!("chat_admin_session={raw}"))
                .header("origin", "http://127.0.0.1:3000")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .unwrap()
        };
        assert_eq!(
            app.clone()
                .oneshot(send("%E5%8E%9F%E8%A7%92%E8%89%B2", "new-role"))
                .await
                .unwrap()
                .status(),
            StatusCode::SEE_OTHER
        );
        let name: String =
            sqlx::query_scalar("SELECT role_name FROM uac_role WHERE id='custom-role'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(name, "new-role");
        assert_eq!(
            app.clone()
                .oneshot(send("new-role", "system-admin"))
                .await
                .unwrap()
                .status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            app.clone()
                .oneshot(send("%E7%AE%A1%E7%90%86%E5%93%A1", "bad-admin"))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        sqlx::query("DELETE FROM uac_role_acl WHERE role_id='chat-admin' AND acl_id='chat-admin-roles-update'").execute(&pool).await.unwrap();
        assert_eq!(
            app.oneshot(send("new-role", "denied"))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        let name: String =
            sqlx::query_scalar("SELECT role_name FROM uac_role WHERE id='custom-role'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(name, "new-role");
    }
}
