pub mod evi1001;

pub(crate) fn routes() -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    axum::Router::new().nest("/evi1001", evi1001::routes())
}
