pub(crate) mod api_dto;
pub mod api_router;
pub mod api_service;
pub mod sql_dto;
pub mod sql_mapper;
pub mod sql_service;
pub(crate) mod web_dto;
#[cfg(not(target_arch = "wasm32"))]
pub mod web_service;
pub mod web_ui;

pub(crate) fn routes(
    pool: sqlx::PgPool,
) -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    use axum::{Extension, Router, routing::get};
    let reports = sql_service::daily::PgDailyReport(pool);
    Router::new()
        .route(
            "/index",
            get(crate::sso::sso1001::api_router::login::dashboard),
        )
        .route(
            "/rat/read-summary/{source}",
            get(crate::sso::sso1001::api_router::login::summary),
        )
        .route(
            "/rat/read-event-summary/{source}/{event_type}",
            get(crate::evi::evi1001::api_router::ingestion::source_kind_summary),
        )
        .route(
            "/rat/export-summary/{source}",
            get(api_router::export::export_summary).layer(Extension(reports.clone())),
        )
        .route(
            "/rat/export-daily-report/{source}",
            get(api_router::export::export_daily).layer(Extension(reports)),
        )
}
