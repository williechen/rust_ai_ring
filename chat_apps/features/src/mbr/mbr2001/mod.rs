#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(db: sqlx::SqlitePool) -> axum::Router {
    crate::sso::sso2002::api_router::signup::routes(db)
}
