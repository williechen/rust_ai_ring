//! SSO1002 管理端本人密碼與 Email 修改的 HTTP 入口。
use crate::common::access::{renewed, session};
use crate::config::authentication::auth::ORIGIN;
use crate::config::state::AppState;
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
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // 重驗本次有效 Session，不能靠前端或先前 GET 的結果授權。
    let row: Option<(String, String, String)> = sqlx::query_as(
        r#"SELECT u.id
            ,u.user_pd
            ,s.credential_fingerprint
        FROM uac_user u
        JOIN uac_login_session s
            ON s.user_id=u.id
        WHERE s.token_hash=$1
            AND s.expires_at>floor(extract(epoch from now()))::bigint
            AND u.user_status='active'"#,
    )
    .bind(digest(&raw))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let (id, current, fingerprint) = row.ok_or(StatusCode::UNAUTHORIZED)?;
    if digest(&current) != fingerprint {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let permit: bool = state
        .permissions
        .allowed_in(
            &mut tx,
            &digest(&raw),
            "/sso/sso1002/index",
            crate::common::access::Crud::Update,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !permit {
        return Err(StatusCode::FORBIDDEN);
    }

    // 計算雜湊期間不占用交易；寫入時再核對權限與原密碼未變。
    drop(tx);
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
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let changed = sqlx::query(
        r#"UPDATE uac_user u
            SET user_pd=$1
                ,user_email=$2
                ,is_init_pd=FALSE
                ,updated_at=now()
        WHERE u.id=$3
            AND u.user_pd=$4
            AND u.user_status='active'
            AND EXISTS(
                SELECT 1
                FROM uac_login_session s
                WHERE s.user_id=u.id
                    AND s.token_hash=$5
                    AND s.expires_at>floor(extract(epoch from now()))::bigint
            )"#,
    )
    .bind(encoded)
    .bind(email)
    .bind(&id)
    .bind(&current)
    .bind(digest(&raw))
    .execute(&mut *tx)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref d) if d.is_unique_violation() => StatusCode::CONFLICT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    })?;
    if changed.rows_affected() == 0 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let permit = state
        .permissions
        .allowed_in(
            &mut tx,
            &digest(&raw),
            "/sso/sso1002/index",
            crate::common::access::Crud::Update,
        )
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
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
