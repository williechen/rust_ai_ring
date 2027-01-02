//! SSO2002 會員本人密碼修改的 HTTP 入口。
use argon2::Argon2;
use argon2::PasswordHash;
use argon2::PasswordHasher;
use argon2::PasswordVerifier;
use axum::Form;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;
use axum::routing::get;
use sqlx::SqlitePool;

use crate::common::member_access::{AccessError, MemberChecks, PASSWORD_ACTION};
use crate::common::web::member_request::{csrf, reject_target_query, verify_csrf};
use crate::sso::sso2002::sql_service;

/// 會員路由的連線池與注入的會員身分、核對介面。
#[derive(Clone)]
struct MemberState {
    pool: SqlitePool,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
    checks: MemberChecks,
}

impl MemberState {
    /// 核對本人可以修改密碼；首次改密前也允許。
    async fn authorize(&self, headers: &HeaderMap) -> Result<String, StatusCode> {
        let digest = self
            .identity
            .session_digest(headers)
            .map_err(AccessError::http_status)?;
        self.checks
            .authorize_on(&self.pool, &digest, PASSWORD_ACTION)
            .await
            .map_err(AccessError::http_status)
    }
}

/// SSO2002 本人改密路由；沿用會員工作階段，尾段由本功能碼 Router 管理。
pub fn routes(
    pool: SqlitePool,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
    checks: MemberChecks,
) -> Router {
    Router::new()
        .route("/index", get(password_page))
        .route("/rat/update-password", axum::routing::post(password))
        .with_state(MemberState {
            identity,
            checks,
            pool,
        })
        .route_layer(axum::middleware::from_fn(reject_target_query))
        .layer(DefaultBodyLimit::max(4096))
}

async fn password_page(
    State(state): State<MemberState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let user = state.authorize(&headers).await?;
    let initial = sql_service::requires_change(&state.pool, &state.checks, &user)
        .await
        .map_err(AccessError::http_status)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Html(crate::sso::sso2002::web_ui::render_password(
            csrf(state.identity.as_ref(), &headers, "member-password")?,
            initial,
        )),
    ))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Password {
    current_password: String,
    new_password: String,
    confirm_password: String,
    csrf: String,
}

async fn password(
    State(state): State<MemberState>,
    headers: HeaderMap,
    Form(form): Form<Password>,
) -> Result<Response, StatusCode> {
    let user = state.authorize(&headers).await?;
    let MemberState {
        pool,
        identity,
        checks,
    } = state;
    verify_csrf(identity.as_ref(), &headers, "member-password", &form.csrf)?;
    if form.current_password.is_empty()
        || form.current_password.len() > 128
        || !(8..=128).contains(&form.new_password.len())
        || form.new_password != form.confirm_password
        || form.new_password == form.current_password
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let current = sql_service::password_hash(&pool, &user)
        .await
        .map_err(AccessError::http_status)?;
    let checked = current.clone();
    let encoded = tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&checked).map_err(|_| StatusCode::UNAUTHORIZED)?;
        Argon2::default()
            .verify_password(form.current_password.as_bytes(), &parsed)
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
        Argon2::default()
            .hash_password(form.new_password.as_bytes())
            .map(|h| h.to_string())
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
    })
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)??;
    let digest = identity
        .session_digest(&headers)
        .map_err(AccessError::http_status)?;
    sql_service::change(
        &pool,
        identity.as_ref(),
        &checks,
        &digest,
        &current,
        &encoded,
    )
    .await
    .map_err(AccessError::http_status)?;
    Ok((
        [
            (
                header::SET_COOKIE,
                "chat_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Redirect::to("/sso/sso2001/index"),
    )
        .into_response())
}
