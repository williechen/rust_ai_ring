use super::super::sql_mapper::CatalogReader;
use axum::{
    Extension,
    extract::Query,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
pub(crate) struct RoleQuery {
    role: String,
}

#[derive(Clone)]
pub(crate) struct CatalogPermit(pub(crate) String);

/// 取得已授權的權限定義，並依 GET 關鍵字呈現清單。
pub(in crate::acl::acl1001) async fn list(
    Extension(CatalogPermit(digest)): Extension<CatalogPermit>,
    Extension(store): Extension<Arc<dyn CatalogReader>>,
    Query(query): Query<super::super::api_dto::CatalogQuery>,
) -> Response {
    let keyword = query.q.trim();
    let result =
        super::super::api_service::read_permissions(store.as_ref(), &digest, keyword).await;
    match result {
        Ok(Some(rows)) => {
            let mut response =
                Html(super::super::web_ui::permission_catalog(rows, keyword)).into_response();
            response
                .extensions_mut()
                .insert(crate::common::access::CatalogReadSucceeded);
            response
        }
        Ok(None) => StatusCode::FORBIDDEN.into_response(),
        Err(()) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

pub(crate) async fn role_grants(
    Extension(CatalogPermit(digest)): Extension<CatalogPermit>,
    Extension(store): Extension<Arc<dyn CatalogReader>>,
    Query(query): Query<RoleQuery>,
) -> Response {
    match super::super::api_service::read_role_grants(store.as_ref(), &digest, &query.role).await {
        Ok(super::super::sql_mapper::RoleGrantRead::Denied) => {
            StatusCode::FORBIDDEN.into_response()
        }
        Ok(super::super::sql_mapper::RoleGrantRead::Missing) => {
            StatusCode::NOT_FOUND.into_response()
        }
        Ok(super::super::sql_mapper::RoleGrantRead::Visible { role, rows }) => {
            telemetry::business_event("analytics", "admin_role_grants_read", "read");
            let mut response = Html(super::super::web_ui::role_grants(role, rows)).into_response();
            response
                .extensions_mut()
                .insert(crate::common::access::CatalogReadSucceeded);
            response
        }
        Err(()) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
