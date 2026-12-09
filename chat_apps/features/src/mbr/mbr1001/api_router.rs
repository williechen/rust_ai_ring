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
        return admin_web::redirect("/admin/login");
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
        Ok(ReadMembers::SignedOut) => admin_web::redirect("/admin/login"),
        Ok(ReadMembers::PasswordRequired) => admin_web::redirect("/admin/password"),
        Ok(ReadMembers::Forbidden) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取會員清單"),
        Err(_) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取會員清單"),
    }
}
