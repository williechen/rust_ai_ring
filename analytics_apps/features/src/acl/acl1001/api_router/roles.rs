use crate::common::access::Crud;
use crate::common::access::{renewed, session};
use crate::config::authentication::auth::ORIGIN;
use crate::config::state::AppState;
use axum::http::header;
use axum::{
    Form,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};
use serde::Deserialize;
use shared::auth::token_digest as digest;

#[derive(Deserialize)]
pub(crate) struct CreateForm {
    name: String,
    csrf: String,
}

#[derive(Deserialize)]
pub(crate) struct RenameForm {
    from: String,
    name: String,
    csrf: String,
}

pub(crate) async fn rename(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<RenameForm>,
) -> Response {
    let (_, raw, _) = match session(&state, &headers).await {
        Ok(value) => value,
        Err(status) => return status.into_response(),
    };
    let mut origins = headers.get_all(header::ORIGIN).iter();
    if origins.next().and_then(|value| value.to_str().ok()) != Some(ORIGIN)
        || origins.next().is_some()
        || form.csrf != digest(&format!("rename-role:{raw}"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    use super::super::sql_service::roles::RenameRole;
    match super::super::sql_service::roles::rename(
        &state.pool,
        &digest(&raw),
        &form.from,
        &form.name,
    )
    .await
    {
        Ok(RenameRole::Renamed) => {
            telemetry::business_event("analytics", "admin_role_rename", "renamed");
            axum::response::Redirect::to("/acl/acl1001/roles").into_response()
        }
        Ok(RenameRole::Duplicate) => StatusCode::CONFLICT.into_response(),
        Ok(RenameRole::Invalid) => StatusCode::BAD_REQUEST.into_response(),
        Ok(RenameRole::Missing) => StatusCode::NOT_FOUND.into_response(),
        Ok(RenameRole::Unauthorized) => StatusCode::UNAUTHORIZED.into_response(),
        Ok(RenameRole::Denied) => StatusCode::FORBIDDEN.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

pub(crate) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<CreateForm>,
) -> Response {
    let (_, raw, _) = match session(&state, &headers).await {
        Ok(value) => value,
        Err(status) => return status.into_response(),
    };
    let mut origins = headers.get_all(header::ORIGIN).iter();
    if origins.next().and_then(|value| value.to_str().ok()) != Some(ORIGIN)
        || origins.next().is_some()
        || form.csrf != digest(&format!("create-role:{raw}"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    match super::super::sql_service::roles::create(&state.pool, &digest(&raw), &form.name).await {
        Ok(super::super::sql_service::roles::CreateRole::Created) => {
            telemetry::business_event("analytics", "admin_role_create", "created");
            axum::response::Redirect::to("/acl/acl1001/roles").into_response()
        }
        Ok(super::super::sql_service::roles::CreateRole::Duplicate) => {
            StatusCode::CONFLICT.into_response()
        }
        Ok(super::super::sql_service::roles::CreateRole::Invalid) => {
            StatusCode::BAD_REQUEST.into_response()
        }
        Ok(super::super::sql_service::roles::CreateRole::Unauthorized) => {
            StatusCode::UNAUTHORIZED.into_response()
        }
        Ok(super::super::sql_service::roles::CreateRole::Denied) => {
            StatusCode::FORBIDDEN.into_response()
        }
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

pub(crate) async fn list(State(state): State<IngestState>, headers: HeaderMap) -> Response {
    let (restricted, raw, seconds) = match session(&state, &headers).await {
        Ok(value) => value,
        Err(status) => return status.into_response(),
    };
    if restricted {
        return StatusCode::FORBIDDEN.into_response();
    }
    match state
        .permissions
        .allowed(&raw, "/acl/acl1001/roles", Crud::Read)
        .await
    {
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
    let pages = match state.permissions.pages(&raw).await {
        Ok(pages) => pages,
        Err(status) => return status.into_response(),
    };
    let can_create = match state
        .permissions
        .allowed(&raw, "/acl/acl1001/roles", Crud::Create)
        .await
    {
        Ok(value) => value,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let can_update = match state
        .permissions
        .allowed(&raw, "/acl/acl1001/roles", Crud::Update)
        .await
    {
        Ok(value) => value,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let can_read_permissions = match state
        .permissions
        .allowed(&raw, "/acl/acl1001/permissions", Crud::Read)
        .await
    {
        Ok(value) => value,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    renewed(
        &state,
        Html(super::super::web_ui::roles(
            rows,
            pages,
            can_create,
            can_update,
            can_read_permissions,
            digest(&format!("create-role:{raw}")),
            digest(&format!("rename-role:{raw}")),
        )),
        &raw,
        seconds,
    )
}
