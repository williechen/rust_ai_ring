pub(crate) mod api_dto;
pub mod api_router;
pub mod api_service;
pub(crate) mod sql_mapper;
pub mod sql_service;
pub(crate) mod web_ui;

use axum::{
    Router,
    routing::{get, post},
};

use crate::evi::evi1001::api_router::ingestion::IngestState;

pub fn usr1001_router(state: IngestState) -> Router {
    Router::new()
        .route("/new", get(crate::usr::usr1001::api_router::accounts::page))
        .route(
            "/{id}/disable",
            post(crate::usr::usr1001::api_router::accounts::disable),
        )
        .route(
            "/{id}/sources",
            post(crate::usr::usr1001::api_router::accounts::update_sources),
        )
        .route(
            "/viewer-detail",
            get(crate::usr::usr1001::api_router::accounts::viewer_detail),
        )
        .route(
            "/viewer-audit",
            get(crate::usr::usr1001::api_router::accounts::viewer_audit),
        )
        .route(
            "/viewer-report-access",
            get(crate::usr::usr1001::api_router::accounts::viewer_report_access),
        )
        .route("/", post(crate::usr::usr1001::api_router::accounts::create))
        .with_state(state)
}
