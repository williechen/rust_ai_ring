use super::api_router::{CatalogState, list, role_grants, role_members};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<CatalogState> {
    Router::new()
        .route(super::PERMISSION_PAGE, get(list))
        .route("/admin/role-permissions", get(role_grants))
        .route("/admin/role-members", get(role_members))
}
