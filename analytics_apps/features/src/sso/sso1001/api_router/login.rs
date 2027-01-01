use crate::config::state::AppState;
use crate::sso::sso1001::api_router::cookie::raw_cookie;

use axum::Form;
use axum::extract::Request;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::middleware::Next;
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Deserialize;
use shared::auth::token_digest as digest;

use crate::config::authentication::auth::ORIGIN;

fn cookie(raw: &str, seconds: i64) -> String {
    format!("analytics_session={raw}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}")
}

pub(crate) fn renewed(response: impl IntoResponse, raw: &str, seconds: i64) -> Response {
    let mut response = response.into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        cookie(raw, seconds).parse().expect("validated hex token"),
    );
    response
}

// 每次受保護請求都重新核對帳號狀態、強制改密碼狀態及密碼指紋。
pub(crate) async fn lookup_session(
    pool: &sqlx::PgPool,
    headers: &HeaderMap,
) -> Result<(bool, String, i64), StatusCode> {
    let raw = raw_cookie(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let found = crate::sso::sso1001::sql_service::session::lookup(pool, &digest(&raw))
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let (restricted, must_change, current, fingerprint, _id) =
        found.ok_or(StatusCode::UNAUTHORIZED)?;
    if digest(&current) != fingerprint {
        return Err(StatusCode::UNAUTHORIZED);
    }
    // 此處只驗證身分；權限、CSRF 與表單檢查仍可能拒絕請求。
    let seconds = crate::sso::sso1001::sql_service::settings::read(pool)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((restricted || must_change, raw, seconds))
}

/// 僅在處理器回傳已授權結果後提交續期。
/// 處理器以相同 Session Cookie 表示續期；登入與登出的 Cookie 值不同，
/// 由各自的交易處理，不在這裡重複續期。
pub(crate) async fn renew_authorized_session(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let raw = raw_cookie(request.headers());
    let mut response = next.run(request).await;
    let Some(raw) = raw else { return response };
    let prefix = format!("analytics_session={raw};");
    let intends_renewal = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|value| value.to_str().is_ok_and(|value| value.starts_with(&prefix)));
    let catalog_read = response
        .extensions_mut()
        .remove::<crate::common::access::CatalogReadSucceeded>()
        .is_some();
    if !intends_renewal && !catalog_read {
        return response;
    }
    if response.status().is_client_error() || response.status().is_server_error() {
        let keep: Vec<_> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter(|value| !value.to_str().is_ok_and(|value| value.starts_with(&prefix)))
            .cloned()
            .collect();
        response.headers_mut().remove(header::SET_COOKIE);
        for value in keep {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
        return response;
    }
    use crate::sso::sso1001::api_service::implementation::RenewalError;
    use crate::sso::sso1001::api_service::implementation::renew;
    let renewed_seconds = renew(
        &crate::sso::sso1001::sql_service::session::PgSessionRenewal(&state.pool),
        &digest(&raw),
    )
    .await
    .map_err(|error| match error {
        RenewalError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        RenewalError::Unauthorized => StatusCode::UNAUTHORIZED,
    });
    match renewed_seconds {
        Ok(seconds) => renewed(response, &raw, seconds),
        Err(status) => status.into_response(),
    }
}

#[derive(Deserialize)]
pub(crate) struct LogoutForm {
    csrf: String,
}

pub(crate) async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<LogoutForm>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }
    let raw = raw_cookie(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    if form.csrf != digest(&format!("logout:{raw}")) {
        return Err(StatusCode::FORBIDDEN);
    }
    sqlx::query("DELETE FROM uac_login_session WHERE token_hash=$1")
        .bind(digest(&raw))
        .execute(&state.pool)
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
