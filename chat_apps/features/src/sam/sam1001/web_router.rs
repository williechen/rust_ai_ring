use super::api_router::{RoleState, list};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<RoleState> {
    Router::new().route("/admin/roles", get(list))
}
