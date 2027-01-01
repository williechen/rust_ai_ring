pub mod acl1001;

pub(crate) fn routes(pool: sqlx::PgPool) -> axum::Router<crate::config::state::AppState> {
    axum::Router::new().nest("/acl1001", acl1001::routes(pool))
}
