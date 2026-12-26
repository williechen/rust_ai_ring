use axum::Router;

use crate::evi::evi1001::api_router::ingestion::IngestState;

pub mod usr1001;

pub fn usr_router(state: IngestState) -> Router {
    Router::new()
        .route_service("/usr1001", usr1001::usr1001_router(state.clone()))
        .with_state(state)
}
