use crate::common::contract::RoomDetails;
use crate::common::member_access::AccessError;
use crate::config::state::AppState;
use crate::config::state::MemberAccessState;
use axum::Extension;
use axum::Json;
use axum::extract::Path;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use sqlx::SqlitePool;

pub async fn get_room(
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<RoomDetails>, StatusCode> {
    let room = crate::msg::msg2001::api_service::implementation::read_room(
        state.room_repository.as_ref(),
        &id,
    )
    .await
    .map_err(|error| match error {
        crate::msg::msg2001::api_service::implementation::DetailsError::Invalid => {
            StatusCode::BAD_REQUEST
        }
        crate::msg::msg2001::api_service::implementation::DetailsError::Missing => {
            StatusCode::NOT_FOUND
        }
        crate::msg::msg2001::api_service::implementation::DetailsError::Mismatch
        | crate::msg::msg2001::api_service::implementation::DetailsError::Store(_) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;
    Ok(Json(RoomDetails {
        id: room.id,
        category_room_id: room.category_room_id,
        category_label: None,
        name: room.name,
        online_count: None,
    }))
}

/// 歷史讀取須在每次 HTTP 請求重新驗證會員與房間排除狀態。
pub async fn room_history(
    State(state): State<AppState>,
    Extension(pool): Extension<SqlitePool>,
    Extension(access): Extension<MemberAccessState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::common::domain::ChatMessage>>, StatusCode> {
    crate::msg::msg2001::api_service::implementation::validate_id(&id)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let member = access
        .identity
        .active_member(&headers)
        .await
        .map_err(access_status)?;
    if access
        .password
        .requires_change(&member)
        .await
        .map_err(access_status)?
    {
        return Err(StatusCode::FORBIDDEN);
    }

    if crate::msg::msg2001::sql_service::room_access::is_excluded(&pool, &member, &id)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    {
        return Err(StatusCode::FORBIDDEN);
    }
    crate::msg::msg2001::api_service::implementation::read(
        state.room_repository.as_ref(),
        state.message_repository.as_ref(),
        &id,
    )
    .await
    .map(Json)
    .map_err(|e| match e {
        crate::msg::msg2001::api_service::implementation::HistoryError::Invalid => {
            StatusCode::BAD_REQUEST
        }
        crate::msg::msg2001::api_service::implementation::HistoryError::Missing => {
            StatusCode::NOT_FOUND
        }
        crate::msg::msg2001::api_service::implementation::HistoryError::Store(_) => {
            StatusCode::SERVICE_UNAVAILABLE
        }
    })
}

fn access_status(error: AccessError) -> StatusCode {
    match error {
        AccessError::Unauthorized => StatusCode::UNAUTHORIZED,
        AccessError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

/// 只允許已授權房間會員讀取該房間目前在線的顯示名稱。
pub async fn room_members(
    State(state): State<AppState>,
    Extension(pool): Extension<SqlitePool>,
    Extension(access): Extension<MemberAccessState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<
    (
        [(axum::http::header::HeaderName, &'static str); 1],
        Json<Vec<String>>,
    ),
    StatusCode,
> {
    if id.trim().is_empty() || id.len() > 40 || id.contains('\0') {
        return Err(StatusCode::BAD_REQUEST);
    }
    crate::msg::msg2001::api_router::socket::authorize_socket(
        &state, &access, &pool, &headers, &id,
    )
    .await?;
    let names = crate::msg::msg2001::api_service::implementation::online_names(
        &crate::msg::msg2001::sql_service::member_names::SqliteMemberNames(pool.clone()),
        state.room_hub.online_members(&id),
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((
        [(axum::http::header::CACHE_CONTROL, "no-store")],
        Json(names),
    ))
}

#[cfg(test)]
mod room_details_tests {
    use super::*;
    use crate::msg::msg2001::api_router::room_http::get_room;
    use axum::extract::Path;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    pub(super) async fn fixture() -> (AppState, sqlx::SqlitePool) {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::common::database::migrate(&pool).await.unwrap();
        sqlx::query("INSERT INTO codemap(category,code,value) VALUES ('room_category','category-14','測試分類')")
            .execute(&pool).await.unwrap();
        let rooms = Arc::new(
            crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(pool.clone()),
        );
        crate::rom::rom2001::api_service::create::create_room(
            rooms.as_ref(),
            crate::rom::rom2001::api_service::create::CreateRoom {
                id: "room-14".into(),
                category_room_id: "category-14".into(),
                name: "第十四天房間".into(),
            },
        )
        .await
        .unwrap();
        let state = crate::config::state::AppState::new(
            leptos_config::get_configuration(None)
                .unwrap()
                .leptos_options,
            rooms,
            Arc::new(
                crate::msg::msg2001::sql_service::messages::SqliteMessageRepository::new(
                    pool.clone(),
                ),
            ),
        );
        (state, pool)
    }

    #[tokio::test]
    async fn returns_exact_saved_room_without_writing() {
        let (state, pool) = fixture().await;
        let response = get_room(State(state.clone()), Path("room-14".into()))
            .await
            .into_response();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let room: RoomDetails = serde_json::from_slice(&body).unwrap();
        assert_eq!(room.id, "room-14");
        assert_eq!(room.category_room_id, "category-14");
        assert_eq!(room.name, "第十四天房間");
        assert_eq!(
            get_room(State(state), Path("absent".into()))
                .await
                .unwrap_err(),
            StatusCode::NOT_FOUND
        );
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        pool.close().await;
    }

    #[tokio::test]
    async fn invalid_input_and_database_failure_are_distinct() {
        let (state, pool) = fixture().await;
        pool.close().await;
        for id in [" ".to_string(), "x".repeat(41), "a\0b".into()] {
            assert_eq!(
                get_room(State(state.clone()), Path(id)).await.unwrap_err(),
                StatusCode::BAD_REQUEST
            );
        }
        assert_eq!(
            get_room(State(state), Path("room-14".into()))
                .await
                .unwrap_err(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}

#[cfg(test)]
mod roster_tests {
    use super::*;
    use crate::msg::msg2001::api_router::room_http::room_members;
    #[tokio::test]
    async fn roster_requires_room_access_and_exposes_only_online_names() {
        let (state, pool) = super::room_details_tests::fixture().await;
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES('roster','default-category','Roster','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('roster-u','roster','hash','roster@example.test','測試會員','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        let token = "f".repeat(64);
        sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('roster-s','roster-u',?,unixepoch()+60)").bind(shared::auth::token_digest(&token)).execute(&pool).await.unwrap();
        assert_eq!(
            room_members(
                State(state.clone()),
                Extension(pool.clone()),
                Extension(MemberAccessState::new(pool.clone())),
                Path("roster".into()),
                HeaderMap::new()
            )
            .await
            .unwrap_err(),
            StatusCode::UNAUTHORIZED
        );
        let mut headers = HeaderMap::new();
        headers.insert("cookie", format!("chat_session={token}").parse().unwrap());
        let a = state
            .room_hub
            .member_joined("roster".into(), "roster-u".into());
        let b = state
            .room_hub
            .member_joined("roster".into(), "roster-u".into());
        let other = state
            .room_hub
            .member_joined("other-room".into(), "other-u".into());
        let (cache, Json(names)) = room_members(
            State(state.clone()),
            Extension(pool.clone()),
            Extension(MemberAccessState::new(pool.clone())),
            Path("roster".into()),
            headers.clone(),
        )
        .await
        .unwrap();
        assert_eq!(cache[0].1, "no-store");
        assert_eq!(names, vec!["測試會員"]);
        drop(a);
        drop(b);
        drop(other);
        assert!(
            room_members(
                State(state.clone()),
                Extension(pool.clone()),
                Extension(MemberAccessState::new(pool.clone())),
                Path("roster".into()),
                headers.clone()
            )
            .await
            .unwrap()
            .1
            .0
            .is_empty()
        );
        sqlx::query("INSERT INTO mbr_exclude(id,mbr_user_id,room_id,created_at,updated_at) VALUES('roster-e','roster-u','roster',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        assert_eq!(
            room_members(
                State(state),
                Extension(pool.clone()),
                Extension(MemberAccessState::new(pool.clone())),
                Path("roster".into()),
                headers
            )
            .await
            .unwrap_err(),
            StatusCode::FORBIDDEN
        );
    }
}
