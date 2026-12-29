pub mod api_router;
pub mod sql_service;
#[cfg(target_arch = "wasm32")]
pub mod web_service;
pub mod web_ui;
pub mod api_dto;
#[cfg(not(target_arch = "wasm32"))]
pub mod api_service;
#[cfg(not(target_arch = "wasm32"))]
pub mod sql_mapper;


#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn routes(db: sqlx::SqlitePool) -> axum::Router {
    crate::sso::sso2001::api_router::signin::account_routes(db.clone()).merge(
        api_router::profile::routes(
            db.clone(),
            crate::config::composition::member_profile_store(db),
        ),
    )
}