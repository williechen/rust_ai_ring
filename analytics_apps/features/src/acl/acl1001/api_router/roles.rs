use super::super::api_service;
use super::super::sql_service::roles::PgRoles;
use crate::common::access::{Crud, OperationError};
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
    let store = PgRoles(state.pool.clone());
    role_change(
        api_service::rename_role(&store, &digest(&raw), &form.from, &form.name).await,
        "admin_role_rename",
        "renamed",
    )
}

/// 角色變更成功後回到清單；名稱不合規則維持 400。
fn role_change(
    result: Result<(), OperationError>,
    event: &'static str,
    outcome: &'static str,
) -> Response {
    match result {
        Ok(()) => {
            telemetry::business_event("analytics", event, outcome);
            axum::response::Redirect::to("/acl/acl1001/roles").into_response()
        }
        Err(OperationError::Invalid) => StatusCode::BAD_REQUEST.into_response(),
        Err(error) => error.http_status().into_response(),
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
    let store = PgRoles(state.pool.clone());
    role_change(
        api_service::create_role(&store, &digest(&raw), &form.name).await,
        "admin_role_create",
        "created",
    )
}

pub(crate) async fn list(State(state): State<AppState>, headers: HeaderMap) -> Response {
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
    let rows = match api_service::list_roles(&PgRoles(state.pool.clone()), &digest(&raw)).await {
        Ok(rows) => rows,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let pages = match state.permissions.pages(&raw).await {
        Ok(pages) => pages,
        Err(error) => return StatusCode::from(error).into_response(),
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
