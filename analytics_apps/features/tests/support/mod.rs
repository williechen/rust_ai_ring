pub mod http;

use analytics_features::evi::evi1001::api_router::ingestion::IngestState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use std::sync::Arc;

pub fn app(pool: sqlx::PgPool, chat: &str, pet: &str) -> axum::Router {
    analytics_features::routes(IngestState {
        pool,
        tokens: Arc::new(IngestTokens {
            chat: chat.into(),
            pet: pet.into(),
        }),
    })
}
