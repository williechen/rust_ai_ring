pub(super) mod roles;

use super::sql_mapper::{PermissionCatalog, ReadCatalog, ReadRoleGrants};
use crate::common::admin_web::{self, AdminPolicy};
use axum::{
    Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
pub(super) struct RoleQuery {
    role: String,
}

#[derive(Clone)]
pub(super) struct CatalogState(AdminPolicy, Arc<dyn PermissionCatalog>);

pub(crate) fn routes(store: impl PermissionCatalog + 'static, policy: AdminPolicy) -> Router {
    super::web_router::routes().with_state(CatalogState(policy, Arc::new(store)))
}

/// 取得已授權的權限定義，並依 GET 關鍵字呈現清單。
pub(super) async fn list(
    State(CatalogState(policy, store)): State<CatalogState>,
    Query(query): Query<super::api_dto::CatalogQuery>,
    headers: HeaderMap,
) -> Response {
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    let digest = shared::auth::token_digest(&raw);
    let keyword = query.q.trim();
    match super::api_service::list(store.as_ref(), &digest, policy.idle_seconds, keyword).await {
        Ok(ReadCatalog::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(ReadCatalog::PasswordRequired) => admin_web::redirect("/sso/sso1002/index"),
        Ok(ReadCatalog::Denied) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取權限定義"),
        Ok(ReadCatalog::Visible { rows, idle }) => {
            let mut result = super::web_ui::catalog(&raw, rows, keyword);
            policy.set_cookie(&mut result, &raw, idle);
            result
        }
        Err(()) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取權限定義"),
    }
}

pub(super) async fn role_grants(
    State(CatalogState(policy, store)): State<CatalogState>,
    Query(query): Query<RoleQuery>,
    headers: HeaderMap,
) -> Response {
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    let digest = shared::auth::token_digest(&raw);
    match super::api_service::role_grants(store.as_ref(), &digest, &query.role, policy.idle_seconds)
        .await
    {
        Ok(ReadRoleGrants::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(ReadRoleGrants::PasswordRequired) => admin_web::redirect("/sso/sso1002/index"),
        Ok(ReadRoleGrants::Denied) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取角色授權"),
        Ok(ReadRoleGrants::Missing) => admin_web::notice(StatusCode::NOT_FOUND, "找不到角色"),
        Ok(ReadRoleGrants::Visible { role, rows, idle }) => {
            telemetry::business_event("chat", "admin_role_grants_read", "read");
            let mut result = super::web_ui::role_grants(&raw, &role, rows);
            policy.set_cookie(&mut result, &raw, idle);
            result
        }
        Err(()) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取角色授權"),
    }
}

pub(super) async fn role_members(
    State(CatalogState(policy, store)): State<CatalogState>,
    Query(query): Query<RoleQuery>,
    headers: HeaderMap,
) -> Response {
    use super::sql_mapper::ReadRoleMembers;
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/sso/sso1001/index");
    };
    let digest = shared::auth::token_digest(&raw);
    match super::api_service::role_members(
        store.as_ref(),
        &digest,
        &query.role,
        policy.idle_seconds,
    )
    .await
    {
        Ok(ReadRoleMembers::SignedOut) => admin_web::redirect("/sso/sso1001/index"),
        Ok(ReadRoleMembers::PasswordRequired) => admin_web::redirect("/sso/sso1002/index"),
        Ok(ReadRoleMembers::Denied) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取角色成員"),
        Ok(ReadRoleMembers::Missing) => admin_web::notice(StatusCode::NOT_FOUND, "找不到角色"),
        Ok(ReadRoleMembers::Visible {
            role,
            members,
            idle,
        }) => {
            let mut response = super::web_ui::role_members(&raw, role, members);
            policy.set_cookie(&mut response, &raw, idle);
            response
        }
        Err(()) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取角色成員"),
    }
}
