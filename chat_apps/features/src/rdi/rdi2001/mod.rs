pub mod api_router;
pub mod api_service;
pub mod sql_service;
pub mod web_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(state: crate::config::state::AppState) -> axum::Router {
    use axum::routing::get;
    axum::Router::new()
        .route("/rat/list-room", get(api_router::directory::list_rooms))
        .route(
            "/rat/list-room-category",
            get(api_router::directory::room_categories),
        )
        .route("/index", get(crate::common::web::ssr::app_handler))
        .with_state(state)
}
