//! SSO1002 管理端本人密碼與 Email 修改的 HTTP 入口。
use crate::common::access::{OperationError, renewed, session};
use crate::config::authentication::auth::ORIGIN;
use crate::config::state::AppState;
use crate::sso::sso1002::sql_service::PgOwnPassword;
use argon2::Argon2;
use argon2::PasswordHash;
use argon2::PasswordHasher;
use argon2::PasswordVerifier;
use axum::Form;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Deserialize;
use shared::auth::token_digest as digest;

pub(crate) async fn change_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (restricted, raw, seconds) = session(&state, &headers).await?;
    let csrf = digest(&format!("change-password:{raw}"));
    let can_update = state
        .permissions
        .allowed(
            &raw,
            "/sso/sso1002/index",
            crate::common::access::Crud::Update,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let pages = state.permissions.pages(&raw).await?;
    let html = super::web_ui::render_change_password_authorized(
        restricted,
        csrf,
        digest(&format!("logout:{raw}")),
        pages,
        can_update,
    );
    Ok(renewed(&state, Html(html), &raw, seconds))
}

#[derive(Deserialize)]
pub(crate) struct PasswordChange {
    current_password: String,
    new_password: String,
    confirm_password: String,
    email: String,
    csrf: String,
}

pub(crate) async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<PasswordChange>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }
    let (_, raw, _seconds) = session(&state, &headers).await?;
    if form.csrf != digest(&format!("change-password:{raw}")) {
        return Err(StatusCode::FORBIDDEN);
    }
    let email = form.email.trim().to_ascii_lowercase();
    let pieces: Vec<_> = email.split('@').collect();
    if !(8..=128).contains(&form.new_password.len())
        || form.current_password.is_empty()
        || form.current_password.len() > 128
        || form.new_password != form.confirm_password
        || form.new_password == form.current_password
        || email.len() > 254
        || !email.is_ascii()
        || email
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        || pieces.len() != 2
        || pieces[0].is_empty()
        || !pieces[1].contains('.')
        || pieces[1].starts_with('.')
        || pieces[1].ends_with('.')
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let store = PgOwnPassword {
        pool: state.pool.clone(),
        sessions: state.sessions.clone(),
        permissions: state.permissions.clone(),
    };
    let token = digest(&raw);
    // 計算雜湊期間不占用交易；寫入時再核對權限與原密碼未變。
    let (id, current) = store
        .current(&token)
        .await
        .map_err(OperationError::http_status)?;
    let verified = current.clone();
    let encoded = tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&verified).map_err(|_| StatusCode::UNAUTHORIZED)?;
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
    store
        .change(&token, &id, &current, &encoded, &email)
        .await
        .map_err(OperationError::http_status)?;
    if !permit {
        return Err(StatusCode::FORBIDDEN);
    }
    state
        .sessions
        .revoke_all_in(&mut tx, &id)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    crate::common::audit::record(&mut *tx, &id, &id, "change_own_password", "changed")
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, "/sso/sso1001/index"),
            (
                header::SET_COOKIE,
                "analytics_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
            ),
        ],
    )
        .into_response())
}
