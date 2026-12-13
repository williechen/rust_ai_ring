use crate::evi::evi1001::api_router::ingestion::IngestState;
use axum::{Router, routing::get};

pub(crate) fn routes() -> Router<IngestState> {
    Router::new()
        .route(
            "/roles/rename",
            axum::routing::post(super::api_router::roles::rename),
        )
        .route(
            "/roles/index",
            get(super::api_router::roles::list).post(super::api_router::roles::create),
        )
}
