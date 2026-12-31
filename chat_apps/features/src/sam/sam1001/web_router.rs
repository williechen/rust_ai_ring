use super::api_router::{RoleState, create, list, rename};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<RoleState> {
    Router::new()
        .route("/roles", get(list))
        .route("/rat/create-role", axum::routing::post(create))
        .route("/rat/update-role-name", axum::routing::post(rename))
}
