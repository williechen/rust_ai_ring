#[cfg(not(target_arch = "wasm32"))]
pub mod api_dto;
#[cfg(not(target_arch = "wasm32"))]
pub mod api_router;
#[cfg(not(target_arch = "wasm32"))]
pub mod api_service;
#[cfg(not(target_arch = "wasm32"))]
pub mod sql_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes() -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/index", get(api_router::implementation::login_page))
        .route(
            "/rat/create-session",
            post(api_router::implementation::login),
        )
        .route("/rat/delete-session", post(api_router::login::logout))
}
