use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, Response},
    routing::get,
};
use sqlx::SqlitePool;
use std::sync::Arc;

use crate::common::member_access::{AccessError, PasswordStatus};
use crate::common::web::member_identity::MemberIdentity;

#[derive(Clone)]
pub struct OwnedRoomsState {
    pool: SqlitePool,
    identity: Arc<dyn MemberIdentity>,
    password: Arc<dyn PasswordStatus>,
}

pub fn routes(
    pool: SqlitePool,
    identity: Arc<dyn MemberIdentity>,
    password: Arc<dyn PasswordStatus>,
) -> Router {
    Router::new()
        .route("/account/owned-rooms", get(page))
        .route_layer(axum::middleware::from_fn(reject_target_query))
        .with_state(OwnedRoomsState {
            pool,
            identity,
            password,
        })
}

async fn reject_target_query(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<Response, StatusCode> {
    if request.uri().query().is_some_and(|query| !query.is_empty()) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok(next.run(request).await)
}

/// 以既有會員 Session 視為唯一身分來源，頁面沒有可自訂的會員欄位。
pub(crate) async fn page(
    State(state): State<OwnedRoomsState>,
    headers: HeaderMap,
) -> Result<Html<String>, StatusCode> {
    let member = state
        .identity
        .active_member(&headers)
        .await
        .map_err(status)?;
    if state
        .password
        .requires_change(&member)
        .await
        .map_err(status)?
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let rows = super::super::sql_service::ownership::list_owned(&state.pool, &member)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Html(super::super::web_ui::owned_rooms::render(rows)))
}

fn status(error: AccessError) -> StatusCode {
    match error {
        AccessError::Unauthorized => StatusCode::UNAUTHORIZED,
        AccessError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}
