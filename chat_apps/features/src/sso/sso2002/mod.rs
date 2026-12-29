pub mod api_router;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(db: sqlx::SqlitePool) -> axum::Router {
    crate::mbr::mbr2002::api_router::profile::password_routes(db)
}
