pub mod api_router;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod api_service;
#[cfg(not(target_arch = "wasm32"))]
mod sql_mapper;
pub mod sql_service;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod web_router;
#[cfg(not(target_arch = "wasm32"))]
mod web_ui;

#[cfg(not(target_arch = "wasm32"))]
mod api_dto;

pub(crate) fn routes(
    pool: sqlx::PgPool,
) -> axum::Router<crate::evi::evi1001::api_router::ingestion::IngestState> {
    web_router::routes(sql_service::permissions::PgPermissionCatalog(pool)).route(
        "/rat/list-navigation",
        axum::routing::get(api_router::acl::navigation),
    )
}
