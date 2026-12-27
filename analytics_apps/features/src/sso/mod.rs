pub mod sso1001;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sso1002;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes() -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    axum::Router::new()
        .nest("/sso1001", sso1001::routes())
        .nest("/sso1002", sso1002::routes())
}
