pub mod api_router;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sql_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
) -> axum::Router {
    api_router::signup::routes(db, identity)
}
