use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Form, Json, Router};
use serde::Deserialize;
use std::sync::Arc;

use crate::common::contract::{CreateRoomRequest, CreateRoomResponse};
use crate::rom::rom2001::api_service::implementation::MemberRoomError;
use crate::rom::rom2001::sql_mapper::CreateRoomFailure;
use crate::rom::rom2001::sql_service::create::CreateRoomState;

/// SSO2001 提供的建房請求憑證契約。
pub trait CreateRoomRequestAccess: Send + Sync {
    /// 從可信 Cookie 取得 Session 摘要；缺少或畸形時拒絕。
    fn session_digest(&self, headers: &HeaderMap) -> Result<String, StatusCode>;
    /// 產生目前 Session 的建房 CSRF 值。
    fn create_csrf(&self, headers: &HeaderMap) -> Result<String, StatusCode>;
    /// 產生目前 Session 的登出 CSRF 值，供既有帳號頁顯示。
    fn logout_csrf(&self, headers: &HeaderMap) -> Result<String, StatusCode>;
}

#[derive(Clone)]
/// 只持有建房用例與 SSO 請求憑證介面的 HTTP 組裝狀態。
pub struct CreateRoomHttpState {
    pub store: CreateRoomState,
    pub request: Arc<dyn CreateRoomRequestAccess>,
}

/// 註冊既有 SSR 建房 URL；JSON URL 仍由公開目錄路由組裝。
pub fn routes(state: CreateRoomHttpState) -> Router {
    Router::new()
        .route("/account/rooms", axum::routing::post(account_create_room))
        .with_state(state)
}

fn verify_csrf(
    state: &CreateRoomHttpState,
    headers: &HeaderMap,
    submitted: &str,
) -> Result<(), StatusCode> {
    if headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        != Some("http://127.0.0.1:3000")
        || submitted != state.request.create_csrf(headers)?
    {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}

fn status(error: CreateRoomFailure) -> StatusCode {
    match error {
        CreateRoomFailure::Unauthorized => StatusCode::UNAUTHORIZED,
        CreateRoomFailure::Forbidden => StatusCode::FORBIDDEN,
        CreateRoomFailure::UnknownCategory => StatusCode::UNPROCESSABLE_ENTITY,
        CreateRoomFailure::Conflict => StatusCode::CONFLICT,
        CreateRoomFailure::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

/// 保留既有 JSON wire，並與 SSR 入口共用同一 ROM2001 寫入用例。
pub async fn create_room_api(
    State(state): State<CreateRoomHttpState>,
    headers: HeaderMap,
    Json(input): Json<CreateRoomRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let digest = state.request.session_digest(&headers)?;
    let token = headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .ok_or(StatusCode::FORBIDDEN)?;
    +    verify_csrf(&state, &headers, token)?;
    let id = state
        .store
        .create(digest, input.name, "default-category".into())
        .await
        .map_err(|error| match error {
            MemberRoomError::InvalidName => StatusCode::UNPROCESSABLE_ENTITY,
            MemberRoomError::Store(error) => status(error),
        })?;
    Ok((StatusCode::CREATED, Json(CreateRoomResponse { id })))
}

#[derive(Deserialize)]
pub(crate) struct AccountRoomForm {
    pub(crate) name: String,
    pub(crate) csrf: String,
    pub(crate) category: Option<String>,
}

/// 保留分類草稿及原有回饋格式；寫入由 ROM2001 SQL Service 完成。
pub(crate) async fn account_create_room(
    State(state): State<CreateRoomHttpState>,
    headers: HeaderMap,
    Form(form): Form<AccountRoomForm>,
) -> Result<Response, StatusCode> {
    let digest = state.request.session_digest(&headers)?;
    verify_csrf(&state, &headers, &form.csrf)?;
    let category = form
        .category
        .as_deref()
        .unwrap_or("default-category")
        .to_owned();
    match state
        .store
        .create(digest, form.name.clone(), category.clone())
        .await
     {
        +        Ok(id) => {
            let axum::response::Html(html) = crate::rom::rom2001::web_service::account_html(
                &state.store.pool,
                state.request.logout_csrf(&headers)?,
                state.request.create_csrf(&headers)?,
                "已建立；可進房或回公開清單".into(),
                String::new(),
                Some(id),
                category,
            )
            .await?;
            Ok((
                StatusCode::CREATED,
                axum::response::Html(
                    crate::mbr::mbr2002::api_router::profile::account_markup(
                        &state.store.pool,
                        &headers,
                        html,
                    )
                    .await?,
                ),
            )
                .into_response())
        }
        Err(MemberRoomError::InvalidName)
        | Err(MemberRoomError::Store(CreateRoomFailure::UnknownCategory)) => {
            let message =
                match crate::rom::rom2001::api_service::create::validate_room_name(&form.name) {
                    Ok(()) => "請選擇有效的聊天室分類",
                    Err(message) => message,
                };
            Ok((
                StatusCode::UNPROCESSABLE_ENTITY,
                crate::rom::rom2001::web_service::account_html(
                    &state.store.pool,
                    state.request.logout_csrf(&headers)?,
                    state.request.create_csrf(&headers)?,
                    message.into(),
                    form.name,
                    None,
                    category,
                )
                .await?,
            )
                .into_response())
        }
        Err(MemberRoomError::Store(error)) => Err(status(error)),
    }
}
