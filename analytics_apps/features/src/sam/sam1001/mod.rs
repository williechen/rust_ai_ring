pub mod api_router;
pub(crate) mod sql_service;
pub mod web_ui;

pub(crate) fn routes() -> axum::Router<crate::config::state::AppState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route(
            "/index",
            get(api_router::session_settings::session_settings_page),
        )
        .route(
            "/rat/update-session-settings",
            post(api_router::session_settings::update_session_settings),
        )
}
