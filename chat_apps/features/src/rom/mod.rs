pub mod rom2001;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(db: sqlx::SqlitePool) -> axum::Router {
    axum::Router::new().nest("/rom2001", rom2001::routes(db))
}
