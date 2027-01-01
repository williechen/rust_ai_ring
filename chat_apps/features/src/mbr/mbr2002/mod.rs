pub mod api_dto;
pub mod api_router;
#[cfg(not(target_arch = "wasm32"))]
pub mod api_service;
#[cfg(not(target_arch = "wasm32"))]
pub mod sql_mapper;
pub mod sql_service;
#[cfg(target_arch = "wasm32")]
pub mod web_service;
pub mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
    profiles: std::sync::Arc<dyn sql_mapper::ProfileStore>,
) -> axum::Router {
    api_router::account::routes(db.clone(), identity.clone())
        .merge(api_router::profile::routes(db, profiles, identity))
}
