use crate::evi::evi1001::api_router::ingestion::IngestState;
use axum::{Router, routing::get};

pub(crate) fn routes(
    catalog: impl super::sql_mapper::CatalogReader + 'static,
) -> Router<IngestState> {
    let catalog: std::sync::Arc<dyn super::sql_mapper::CatalogReader> =
        std::sync::Arc::new(catalog);
    Router::new()
        .route(
            "/page/permissions",
            get(super::api_router::catalog::list).layer(axum::Extension(catalog.clone())),
        )
        .route(
            "/page/roles/permissions",
            get(super::api_router::catalog::role_grants).layer(axum::Extension(catalog)),
        )
        .route(
            "/update-role-name",
            axum::routing::post(super::api_router::roles::rename),
        )
        .route("/page/roles", get(super::api_router::roles::list))
        .route(
            "/create-role",
            axum::routing::post(super::api_router::roles::create),
        )
}
