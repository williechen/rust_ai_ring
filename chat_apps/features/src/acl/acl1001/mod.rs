mod api_dto;
pub(crate) mod api_router;
mod api_service;
mod sql_mapper;
pub(crate) mod sql_service;
mod web_router;
mod web_ui;

const PERMISSION_PAGE: &str = "/acl/acl1001/index";
#[cfg(test)]
mod tests;

#[cfg(feature = "ssr")]
pub(crate) fn routes(
    db: sqlx::SqlitePool,
    policy: crate::common::admin_web::AdminPolicy,
) -> axum::Router {
    api_router::routes(
        sql_service::SqlitePermissionCatalog(db.clone()),
        policy.clone(),
    )
    .merge(crate::sam::sam1001::api_router::routes(db, policy))
    .layer(axum::extract::DefaultBodyLimit::max(8192))
    .layer(axum::middleware::from_fn(
        crate::common::admin_web::private_response,
    ))
}
