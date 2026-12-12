use crate::acl::acl1001::api_router::acl::{self, Crud};
use crate::evi::evi1001::api_router::ingestion::IngestState;
use crate::sso::sso1001::api_router::login::{digest, renewed, session};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};

pub(crate) async fn list(State(state): State<IngestState>, headers: HeaderMap) -> Response {
    let (restricted, raw, seconds) = match session(&state, &headers).await {
        Ok(value) => value,
        Err(status) => return status.into_response(),
    };
    if restricted {
        return StatusCode::FORBIDDEN.into_response();
    }
    match acl::allowed(&state, &raw, "/roles/index", Crud::Read).await {
        Ok(true) => {}
        Ok(false) => return StatusCode::FORBIDDEN.into_response(),
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
    let rows = match super::super::api_service::list_roles(
        &super::super::sql_service::roles::PgRoles(state.pool.clone()),
        &digest(&raw),
    )
    .await
    {
        Ok(rows) => rows,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let pages = match acl::pages(&state, &raw).await {
        Ok(pages) => pages,
        Err(status) => return status.into_response(),
    };
    renewed(
        Html(super::super::web_ui::roles(rows, pages)),
        &raw,
        seconds,
    )
}
