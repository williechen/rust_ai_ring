use super::api_dto::Search;
use super::{api_service, sql_mapper::ReadMembers, sql_service::SqliteMemberList, web_ui};
use crate::common::admin_web::{self, AdminPolicy};
use axum::{
    Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};

#[derive(Clone)]
pub(super) struct MemberRouteState(AdminPolicy, sqlx::SqlitePool);

pub(crate) fn routes(pool: sqlx::SqlitePool, policy: AdminPolicy) -> Router {
    super::web_router::routes().with_state(MemberRouteState(policy, pool))
}

pub(super) async fn list(
    State(MemberRouteState(policy, pool)): State<MemberRouteState>,
    headers: HeaderMap,
    Query(query): Query<Search>,
) -> Response {
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    let keyword = query.q.unwrap_or_default();
    match api_service::list_members(&SqliteMemberList(pool), &raw, &keyword, policy.idle_seconds)
        .await
    {
        Ok(ReadMembers::Visible(rows, seconds)) => {
            let mut res = web_ui::members(&raw, keyword, rows);
            policy.set_cookie(&mut res, &raw, seconds);
            res
        }
        Ok(ReadMembers::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(ReadMembers::PasswordRequired) => admin_web::redirect("/sso/sso1002/index"),
        Ok(ReadMembers::Forbidden) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取會員清單"),
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取會員清單"),
    }
}

pub(super) async fn detail(
    State(MemberRouteState(policy, pool)): State<MemberRouteState>,
    headers: HeaderMap,
    Query(query): Query<super::api_dto::MemberId>,
) -> Response {
    use super::sql_mapper::Inspection;
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    match api_service::member_detail(
        &SqliteMemberList(pool),
        &raw,
        &query.id,
        policy.idle_seconds,
    )
    .await
    {
        Ok(Inspection::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(Inspection::PasswordRequired) => admin_web::redirect("/sso/sso1002/index"),
        Ok(Inspection::Forbidden) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取會員"),
        Ok(Inspection::Missing) => admin_web::notice(StatusCode::NOT_FOUND, "找不到會員"),
        Ok(Inspection::Visible(member, seconds)) => {
            let mut response = web_ui::detail(&raw, member);
            policy.set_cookie(&mut response, &raw, seconds);
            response
        }
        Err(()) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取會員"),
    }
}

pub(super) async fn roles(
    State(MemberRouteState(policy, pool)): State<MemberRouteState>,
    headers: HeaderMap,
    Query(query): Query<super::api_dto::MemberId>,
) -> Response {
    use super::sql_mapper::Inspection;
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    match api_service::member_roles(
        &SqliteMemberList(pool),
        &raw,
        &query.id,
        policy.idle_seconds,
    )
    .await
    {
        Ok(Inspection::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(Inspection::PasswordRequired) => admin_web::redirect("/sso/sso1002/index"),
        Ok(Inspection::Forbidden) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取會員角色"),
        Ok(Inspection::Missing) => admin_web::notice(StatusCode::NOT_FOUND, "找不到會員"),
        Ok(Inspection::Visible(member, seconds)) => {
            let mut response = web_ui::roles(&raw, member);
            policy.set_cookie(&mut response, &raw, seconds);
            response
        }
        Err(()) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取會員角色"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, header},
    };
    use tower::ServiceExt;

    pub(super) async fn fixture(pool: &sqlx::SqlitePool) -> (Router, String) {
        use crate::sso::sso1001::{api_service, sql_service::SqliteAdminAuth};
        api_service::initialize(&SqliteAdminAuth(pool.clone()))
            .await
            .unwrap();
        let id: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='admin'")
            .fetch_one(pool)
            .await
            .unwrap();
        sqlx::query("UPDATE uac_user SET is_init_pd=0 WHERE id=?")
            .bind(&id)
            .execute(pool)
            .await
            .unwrap();
        let raw = "e".repeat(64);
        sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('inspect-session',?,?,0,unixepoch()+1800)")
            .bind(&id).bind(shared::auth::token_digest(&raw)).execute(pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('fixture-a','fixture-member','unused','private@example.test','測試會員','active',0,'2026-12-01 02:03:04','2026-12-01 02:03:04')")
            .execute(pool).await.unwrap();
        (
            axum::Router::new().nest(
                "/mbr/mbr1001",
                routes(pool.clone(), AdminPolicy::load().unwrap()),
            ),
            raw,
        )
    }

    /// 清單連到精確會員的建立資料，撤權後拒絕直接請求。
    #[sqlx::test(migrations = "./migrations")]
    async fn mbr1001_integration_002_reads_selected_member_detail(pool: sqlx::SqlitePool) {
        let (app, raw) = fixture(&pool).await;
        let req = |u| {
            Request::get(u)
                .header(header::COOKIE, format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap()
        };
        let listing = app
            .clone()
            .oneshot(req("/mbr/mbr1001/index"))
            .await
            .unwrap();
        assert!(
            String::from_utf8_lossy(&to_bytes(listing.into_body(), 128 * 1024).await.unwrap())
                .contains("action=\"/mbr/mbr1001/detail\"")
        );
        let page = app
            .clone()
            .oneshot(req("/mbr/mbr1001/detail?id=fixture-a"))
            .await
            .unwrap();
        assert_eq!(page.status(), StatusCode::OK);
        let body = to_bytes(page.into_body(), 128 * 1024).await.unwrap();
        assert!(String::from_utf8_lossy(&body).contains("2026-12-01 02:03:04"));
        assert!(!String::from_utf8_lossy(&body).contains("private@example.test"));
        assert_eq!(
            app.clone()
                .oneshot(req("/mbr/mbr1001/detail?id=missing"))
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        sqlx::query("DELETE FROM uac_role_acl WHERE acl_id='chat-admin-members-read'")
            .execute(&pool)
            .await
            .unwrap();
        let denied = app
            .oneshot(req("/mbr/mbr1001/detail?id=fixture-a"))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert!(!denied.headers().contains_key(header::SET_COOKIE));
    }

    /// 會員角色來自會員資料表，未指派帳號不沿用別人的角色。
    #[sqlx::test(migrations = "./migrations")]
    async fn mbr1001_integration_003_reads_only_selected_member_roles(pool: sqlx::SqlitePool) {
        let (app, raw) = fixture(&pool).await;
        sqlx::query("INSERT INTO mbr_role(id,role_name,role_status,created_at,updated_at) VALUES('fixture-role','活動參與者','active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
          .execute(&pool).await.unwrap();
        let req = |u| {
            Request::get(u)
                .header(header::COOKIE, format!("chat_admin_session={raw}"))
                .body(Body::empty())
                .unwrap()
        };
        let detail = app
            .clone()
            .oneshot(req("/mbr/mbr1001/detail?id=fixture-a"))
            .await
            .unwrap();
        assert!(
            String::from_utf8_lossy(&to_bytes(detail.into_body(), 128 * 1024).await.unwrap())
                .contains("action=\"/mbr/mbr1001/roles\"")
        );
        let url = "/mbr/mbr1001/roles?id=fixture-a";
        let empty = app.clone().oneshot(req(url)).await.unwrap();
        assert_eq!(empty.status(), StatusCode::OK);
        assert!(
            String::from_utf8_lossy(&to_bytes(empty.into_body(), 128 * 1024).await.unwrap())
                .contains("尚無有效會員角色")
        );
        sqlx::query("INSERT INTO mbr_user_role(user_id,role_id,created_at) VALUES('fixture-a','fixture-role',CURRENT_TIMESTAMP)")
          .execute(&pool).await.unwrap();
        let actual = app.clone().oneshot(req(url)).await.unwrap();
        assert!(
            String::from_utf8_lossy(&to_bytes(actual.into_body(), 128 * 1024).await.unwrap())
                .contains("活動參與者")
        );
        sqlx::query("DELETE FROM uac_role_acl WHERE acl_id='chat-admin-members-read'")
            .execute(&pool)
            .await
            .unwrap();
        let denied = app.oneshot(req(url)).await.unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert!(!denied.headers().contains_key(header::SET_COOKIE));
    }
}
