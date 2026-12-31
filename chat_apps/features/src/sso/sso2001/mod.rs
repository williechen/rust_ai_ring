pub mod api_router;
pub mod api_service;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sql_mapper;
pub mod sql_service;
pub mod web_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(db: sqlx::SqlitePool, state: crate::config::state::AppState) -> axum::Router {
    use axum::routing::get;
    axum::Router::new()
        .route("/index", get(crate::common::web::ssr::app_handler))
        .with_state(state)
        .merge(api_router::signin::routes(db.clone()))
        .merge(api_router::logout::routes(db))
}
