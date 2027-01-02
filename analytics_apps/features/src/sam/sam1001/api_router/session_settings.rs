//! SAM1001 Session 閒置政策頁面與更新的 HTTP 入口。
use crate::common::access::{OperationError, renewed, session};
use crate::config::authentication::auth::ORIGIN;
use crate::config::state::AppState;
use axum::Form;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Html;
use axum::response::Redirect;
use axum::response::Response;
use shared::auth::token_digest as digest;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SessionSettingsForm {
    idle_seconds: i64,
    csrf: String,
}

pub(crate) async fn session_settings_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (restricted, raw, seconds) = session(&state, &headers).await?;
    if restricted {
        return Err(StatusCode::FORBIDDEN);
    }
    let configured = state
        .sessions
        .idle_seconds()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let can_update = state
        .permissions
        .allowed(
            &raw,
            "/sam/sam1001/index",
            crate::common::access::Crud::Update,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let pages = state.permissions.pages(&raw).await?;
    let html = crate::sam::sam1001::web_ui::session_settings::render_session_settings(
        configured,
        digest(&format!("session-settings:{raw}")),
        digest(&format!("logout:{raw}")),
        pages,
        can_update,
    );
    Ok(renewed(&state, Html(html), &raw, seconds))
}

pub(crate) async fn update_session_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<SessionSettingsForm>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }
    let (restricted, raw, _) = session(&state, &headers).await?;
    if restricted || form.csrf != digest(&format!("session-settings:{raw}")) {
        return Err(StatusCode::FORBIDDEN);
    }
    if !state.sessions.valid_idle_seconds(form.idle_seconds) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    crate::sam::sam1001::sql_service::update_idle_seconds(
        &state.pool,
        state.sessions.as_ref(),
        state.permissions.as_ref(),
        &digest(&raw),
        form.idle_seconds,
    )
    .await
    .map_err(OperationError::http_status)?;
    // 讀回同一政策並再次續期，使回應 Cookie 與資料庫的有效期限一致。
    let (_, raw, seconds) = session(&state, &headers).await?;
    Ok(renewed(
        &state,
        Redirect::to("/sam/sam1001/index"),
        &raw,
        seconds,
    ))
}
