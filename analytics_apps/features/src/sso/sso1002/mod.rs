use crate::evi::evi1001::api_router::ingestion::IngestState;
use axum::{
    Router,
    routing::{get, post},
};

pub(crate) fn routes() -> Router<IngestState> {
    Router::new()
        .route(
            "/index",
            get(crate::sso::sso1001::api_router::login::change_page),
        )
        .route(
            "/rat/update-password",
            post(crate::sso::sso1001::api_router::login::change_password),
        )
}
