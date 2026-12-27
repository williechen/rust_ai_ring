pub mod rpt1001;

pub(crate) fn routes(
    pool: sqlx::PgPool,
) -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    axum::Router::new().nest("/rpt1001", rpt1001::routes(pool))
}
