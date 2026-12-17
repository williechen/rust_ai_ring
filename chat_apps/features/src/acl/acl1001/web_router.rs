use super::api_router::{CatalogState, list};
use axum::{Router, routing::get};

pub(super) fn routes() -> Router<CatalogState> {
    Router::new().route(super::PERMISSION_PAGE, get(list))
}
