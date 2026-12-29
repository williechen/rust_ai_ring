pub mod api_dto;
pub mod api_router;
pub mod api_service;
pub(crate) mod sql_mapper;
pub mod sql_service;

pub(crate) fn routes() -> axum::Router<api_router::ingestion::IngestState> {
    axum::Router::new().route(
        "/rat/create-event",
        axum::routing::post(api_router::ingestion::ingest),
    )
}
