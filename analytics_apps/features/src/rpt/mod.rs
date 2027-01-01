pub mod rpt1001;

pub(crate) fn routes(pool: sqlx::PgPool) -> axum::Router<crate::config::state::AppState> {
    axum::Router::new().nest("/rpt1001", rpt1001::routes(pool))
}
