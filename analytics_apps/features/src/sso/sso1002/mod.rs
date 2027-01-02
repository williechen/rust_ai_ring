pub mod api_router;
pub(crate) mod sql_service;
pub mod web_ui;

use crate::config::state::AppState;
use axum::{
    Router,
    routing::{get, post},
};

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/index", get(api_router::change_page))
        .route("/rat/update-password", post(api_router::change_password))
}
