use super::api_router::{RoleState, create, list, rename};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<RoleState> {
    Router::new()
        .route("/admin/roles", get(list).post(create))
        .route("/admin/roles/rename", axum::routing::post(rename))
}
