pub mod acl1001;

pub(crate) fn routes(
    pool: sqlx::PgPool,
) -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    axum::Router::new().nest("/acl1001", acl1001::routes(pool))
}
