//! SAM1001 Session 閒置政策頁面與更新的 HTTP 入口。
use crate::common::access::{renewed, session};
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
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // 寫設定前在同一交易重新核對 Session、帳號與權限。
    let row: Option<(String, String, String, bool, bool)> = sqlx::query_as(
        "SELECT u.id,u.user_pd,s.credential_fingerprint,s.restricted,u.is_init_pd
         FROM uac_user u JOIN uac_login_session s ON s.user_id=u.id
         WHERE s.token_hash=$1
           AND s.expires_at>floor(extract(epoch from now()))::bigint
           AND u.user_status='active'",
    )
    .bind(digest(&raw))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let (actor, encoded, fingerprint, restricted, initial) = row.ok_or(StatusCode::UNAUTHORIZED)?;
    if restricted || initial {
        return Err(StatusCode::FORBIDDEN);
    }
    if digest(&encoded) != fingerprint {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let grant: bool = state
        .permissions
        .allowed_in(
            &mut tx,
            &digest(&raw),
            "/sam/sam1001/index",
            crate::common::access::Crud::Update,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !grant {
        return Err(StatusCode::FORBIDDEN);
    }
    state
        .sessions
        .set_idle_seconds_in(&mut tx, form.idle_seconds)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    crate::common::audit::record(&mut *tx, &actor, &actor, "set_session_idle", "updated")
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // 讀回同一政策並再次續期，使回應 Cookie 與資料庫的有效期限一致。
    let (_, raw, seconds) = session(&state, &headers).await?;
    Ok(renewed(
        &state,
        Redirect::to("/sam/sam1001/index"),
        &raw,
        seconds,
    ))
}
