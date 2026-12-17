use super::sql_mapper::{PermissionCatalog, ReadCatalog};
use crate::common::admin_web::{self, AdminPolicy};
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct CatalogState(AdminPolicy, Arc<dyn PermissionCatalog>);

pub(crate) fn routes(store: impl PermissionCatalog + 'static, policy: AdminPolicy) -> Router {
    super::web_router::routes().with_state(CatalogState(policy, Arc::new(store)))
}

pub(super) async fn list(
    State(CatalogState(policy, store)): State<CatalogState>,
    headers: HeaderMap,
) -> Response {
    let Some(raw) = admin_web::token(&headers) else {
        return admin_web::redirect("/admin/login");
    };
    let digest = shared::auth::token_digest(&raw);
    match super::api_service::list(store.as_ref(), &digest, policy.idle_seconds).await {
        Ok(ReadCatalog::SignedOut) => admin_web::redirect("/admin/login"),
        Ok(ReadCatalog::PasswordRequired) => admin_web::redirect("/admin/password"),
        Ok(ReadCatalog::Denied) => admin_web::notice(StatusCode::FORBIDDEN, "無權讀取權限定義"),
        Ok(ReadCatalog::Visible { rows, idle }) => {
            let mut result = super::web_ui::catalog(&raw, rows);
            policy.set_cookie(&mut result, &raw, idle);
            result
        }
        Err(()) => admin_web::notice(StatusCode::SERVICE_UNAVAILABLE, "無法讀取權限定義"),
    }
}
