use crate::acl::acl1001::api_router::roles::{RoleState, create, list, rename};
use axum::{Router, routing::get};

pub(in crate::acl::acl1001) fn routes() -> Router<RoleState> {
    Router::new()
        .route("/roles", get(list))
        .route("/rat/create-role", axum::routing::post(create))
        .route("/rat/update-role-name", axum::routing::post(rename))
}
