use super::api_router::{CatalogState, list, role_grants};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<CatalogState> {
    Router::new()
        .route(super::PERMISSION_PAGE, get(list))
        .route("/admin/role-permissions", get(role_grants))
}
