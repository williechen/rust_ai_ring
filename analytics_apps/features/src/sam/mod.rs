pub mod sam1001;

pub(crate) fn routes() -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    axum::Router::new().nest("/sam1001", sam1001::routes())
}
