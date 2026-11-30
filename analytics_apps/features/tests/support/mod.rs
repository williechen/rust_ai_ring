pub mod http;

use analytics_features::evi::evi1001::api_router::ingestion::IngestState;
use analytics_features::evi::evi1001::api_router::ingestion::IngestTokens;
use analytics_features::sso::sso1001::api_router::login as password_login;
use std::sync::Arc;

pub fn app(pool: sqlx::PgPool, chat: &str, pet: &str) -> axum::Router {
    password_login::build(IngestState {
        pool,
        tokens: Arc::new(IngestTokens {
            chat: chat.into(),
            pet: pet.into(),
        }),
    })
}
