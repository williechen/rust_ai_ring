use super::api_router::{CatalogState, list, role_grants, role_members};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<CatalogState> {
    Router::new()
        .route("/page", get(list))
        .route("/page/role-permissions", get(role_grants))
        .route("/page/role-members", get(role_members))
}
