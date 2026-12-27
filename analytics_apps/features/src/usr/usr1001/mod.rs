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

/// USR1001 僅定義功能碼內的頁面與 Action。
pub(crate) fn routes() -> Router<IngestState> {
    Router::new()
        .route("/page", get(api_router::accounts::page))
        .route(
            "/update-account-status/{id}",
            post(api_router::accounts::disable),
        )
        .route(
            "/update-source-permission/{id}",
            post(api_router::accounts::update_sources),
        )
        .route(
            "/page/viewer-detail",
            get(api_router::accounts::viewer_detail),
        )
        .route(
            "/page/viewer-audit",
            get(api_router::accounts::viewer_audit),
        )
        .route(
            "/page/viewer-report-access",
            get(api_router::accounts::viewer_report_access),
        )
        .route("/create-account", post(api_router::accounts::create))
}
