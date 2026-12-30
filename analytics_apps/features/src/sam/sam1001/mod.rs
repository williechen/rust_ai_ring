pub mod api_router;
pub mod sql_service;
pub mod web_ui;

pub(crate) fn routes() -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route(
            "/index",
            get(crate::sso::sso1001::api_router::login::session_settings_page),
        )
        .route(
            "/rat/update-session-settings",
            post(crate::sso::sso1001::api_router::login::update_session_settings),
        )
}
