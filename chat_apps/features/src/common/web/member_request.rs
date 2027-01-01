//! 會員表單請求共用的 CSRF、來源與錯誤對應。
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;

use crate::common::member_access::AccessError;
use crate::common::web::member_identity::MemberIdentity;

pub(crate) fn db_error(e: sqlx::Error) -> StatusCode {
    match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => StatusCode::CONFLICT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}

pub(crate) fn csrf(
    identity: &dyn MemberIdentity,
    headers: &HeaderMap,
    operation: &str,
) -> Result<String, StatusCode> {
    identity
        .csrf(headers, operation)
        .map_err(AccessError::http_status)
}

pub(crate) fn verify_csrf(
    identity: &dyn MemberIdentity,
    headers: &HeaderMap,
    operation: &str,
    value: &str,
) -> Result<(), StatusCode> {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some("http://127.0.0.1:3000")
        || csrf(identity, headers, operation)? != value
    {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}

/// 本人操作不接受以查詢字串指定目標。
pub(crate) async fn reject_target_query(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<Response, StatusCode> {
    if request.uri().query().is_some_and(|q| !q.is_empty()) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok(next.run(request).await)
}
