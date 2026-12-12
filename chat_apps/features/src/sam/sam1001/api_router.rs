use crate::common::admin_web::{self, AdminPolicy};
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
};

#[derive(Clone)]
pub(super) struct RoleState(AdminPolicy, sqlx::SqlitePool);

pub(crate) fn routes(pool: sqlx::SqlitePool, policy: AdminPolicy) -> Router {
    super::web_router::routes().with_state(RoleState(policy, pool))
}

pub(super) async fn list(
    State(RoleState(policy, pool)): State<RoleState>,
    headers: HeaderMap,
) -> Response {
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/admin/login");
    };
    let digest = shared::auth::token_digest(&raw);
    match super::api_service::list_roles(
        &super::sql_service::SqliteRoles(pool),
        &digest,
        policy.idle_seconds,
    )
    .await
    {
        Ok(super::sql_mapper::Roles::SignedOut) => admin_web::redirect("/admin/login"),
        Ok(super::sql_mapper::Roles::PasswordRequired) => admin_web::redirect("/admin/password"),
        Ok(super::sql_mapper::Roles::Forbidden) => {
            admin_web::notice(StatusCode::FORBIDDEN, "無權讀取管理角色")
        }
        Ok(super::sql_mapper::Roles::Visible(rows, seconds)) => {
            let mut response = super::web_ui::roles(&raw, rows);
            policy.set_cookie(&mut response, &raw, seconds);
            response
        }
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取管理角色"),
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
        let app = routes(pool.clone(), policy.clone()).merge(
            crate::mbr::mbr1001::api_router::routes(pool.clone(), policy),
        );
        let guest = app
            .clone()
            .oneshot(Request::get("/admin/roles").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(guest.status(), StatusCode::SEE_OTHER);
        let request = || {
            Request::get("/admin/roles")
                .header("cookie", format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap()
        };
        let entry = app
            .clone()
            .oneshot(
                Request::get("/admin/members")
                    .header("cookie", format!("chat_admin_session={raw}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(entry.status(), StatusCode::OK);
        let entry_html = to_bytes(entry.into_body(), 100_000).await.unwrap();
        assert!(String::from_utf8_lossy(&entry_html).contains("href=\"/admin/roles\""));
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
}
