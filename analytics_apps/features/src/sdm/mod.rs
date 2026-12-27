//! Analytics 來源管理（A02/A05）。
pub(crate) mod sdm1001;

pub(crate) fn routes(
    pool: sqlx::PgPool,
) -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    axum::Router::new().nest("/sdm1001", sdm1001::api_router::routes(pool))
}
