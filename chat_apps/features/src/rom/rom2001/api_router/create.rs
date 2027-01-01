use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Form, Json, Router};
use serde::Deserialize;
use std::sync::Arc;

use crate::common::contract::{CreateRoomRequest, CreateRoomResponse};
use crate::common::member_access::AccessError;
use crate::common::web::account_page::{AccountDraft, AccountPage};
use crate::common::web::member_identity::MemberIdentity;
use crate::common::web::member_request::verify_csrf;
use crate::rom::rom2001::api_service::implementation::MemberRoomError;
use crate::rom::rom2001::sql_mapper::CreateRoomFailure;
use crate::rom::rom2001::sql_service::create::CreateRoomState;

#[derive(Clone)]
/// 只持有建房用例、會員身分與本人入口頁介面的 HTTP 組裝狀態。
pub struct CreateRoomHttpState {
    pub store: CreateRoomState,
    pub identity: Arc<dyn MemberIdentity>,
    pub page: Arc<dyn AccountPage>,
}

/// 註冊既有 SSR 建房 URL；JSON URL 仍由公開目錄路由組裝。
pub fn routes(state: CreateRoomHttpState) -> Router {
    Router::new()
        .route("/rat/create-room", axum::routing::post(account_create_room))
        .with_state(state)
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
    let digest = state
        .identity
        .session_digest(&headers)
        .map_err(AccessError::http_status)?;
    let token = headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .ok_or(StatusCode::FORBIDDEN)?;
    verify_csrf(state.identity.as_ref(), &headers, "create-room", token)?;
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
    let digest = state
        .identity
        .session_digest(&headers)
        .map_err(AccessError::http_status)?;
    verify_csrf(state.identity.as_ref(), &headers, "create-room", &form.csrf)?;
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
        Ok(id) => {
            let page = state
                .page
                .page(
                    &headers,
                    AccountDraft {
                        message: "已建立；可進房或回公開清單".into(),
                        name: String::new(),
                        room_id: Some(id),
                        category,
                    },
                )
                .await?;
            Ok((StatusCode::CREATED, page).into_response())
        }
        Err(MemberRoomError::InvalidName)
        | Err(MemberRoomError::Store(CreateRoomFailure::UnknownCategory)) => {
            let message =
                match crate::rom::rom2001::api_service::create::validate_room_name(&form.name) {
                    Ok(()) => "請選擇有效的聊天室分類",
                    Err(message) => message,
                };
            let page = state
                .page
                .draft_page(
                    &headers,
                    AccountDraft {
                        message: message.into(),
                        name: form.name,
                        room_id: None,
                        category,
                    },
                )
                .await?;
            Ok((StatusCode::UNPROCESSABLE_ENTITY, page).into_response())
        }
        Err(MemberRoomError::Store(error)) => Err(status(error)),
    }
}

#[cfg(test)]
mod account_room_tests {
    use super::*;
    use axum::http::header;

    #[tokio::test]
    async fn logged_in_account_rejects_newline_without_room_write() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::common::database::migrate(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user (id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES ('day35','learner35','unused','day35@example.test','Learner','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user_role(user_id,role_id,created_at) VALUES('day35','member-default',CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        let raw = "b".repeat(64);
        sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES ('s35','day35',?1,unixepoch()+60)")
            .bind(shared::auth::token_digest(&raw))
            .execute(&pool).await.unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("chat_session={raw}").parse().unwrap(),
        );
        headers.insert(header::ORIGIN, "http://127.0.0.1:3000".parse().unwrap());
        let csrf = shared::auth::token_digest(&format!("create-room:{raw}"));
        let response = account_create_room(
            State(crate::config::composition::room_create_http_state(
                pool.clone(),
            )),
            headers,
            Form(AccountRoomForm {
                name: "房\n間".into(),
                csrf,
                category: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM rooms")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        pool.close().await;
    }
}
