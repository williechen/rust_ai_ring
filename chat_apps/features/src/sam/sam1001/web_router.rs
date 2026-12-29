use super::api_router::{RoleState, create, list, rename};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<RoleState> {
    Router::new()
        .route("/page/roles", get(list))
        .route("/create-role", axum::routing::post(create))
        .route("/update-role-name", axum::routing::post(rename))
}
