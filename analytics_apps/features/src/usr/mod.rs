pub mod usr1001;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes() -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    axum::Router::new().nest("/usr1001", usr1001::routes())
}
