use super::super::sql_mapper::CatalogReader;
use axum::{
    Extension,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct CatalogPermit(pub(crate) String);
#[derive(Clone)]
pub(crate) struct CatalogReadSucceeded;

pub(crate) async fn list(
    Extension(CatalogPermit(digest)): Extension<CatalogPermit>,
    Extension(store): Extension<Arc<dyn CatalogReader>>,
) -> Response {
    let result = super::super::api_service::read_permissions(store.as_ref(), &digest).await;
    match result {
        Ok(Some(rows)) => {
            let mut response = Html(super::super::web_ui::permission_catalog(rows)).into_response();
            response.extensions_mut().insert(CatalogReadSucceeded);
            response
        }
        Ok(None) => StatusCode::FORBIDDEN.into_response(),
        Err(()) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
