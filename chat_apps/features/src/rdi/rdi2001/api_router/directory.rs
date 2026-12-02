use crate::common::contract::CreateRoomRequest;
use crate::common::contract::CreateRoomResponse;
use crate::config::state::AppState;
use axum::Extension;
use axum::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
}

pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: state.service_name,
    })
}

pub async fn create_room(
    State(state): State<AppState>,
    Json(request): Json<CreateRoomRequest>,
) -> Result<(StatusCode, Json<CreateRoomResponse>), StatusCode> {
    if crate::rom::rom2001::api_service::create::validate_room_name(&request.name).is_err() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let room = crate::rom::rom2001::api_service::create::create_room(
        state.room_repository.as_ref(),
        crate::rom::rom2001::api_service::create::CreateRoom {
            id: uuid::Uuid::new_v4().to_string(),
            category_room_id: "default-category".to_string(),
            name: request.name,
        },
    )
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // 儲存介面確認建立成功才回傳 201，JSON 仍只含原有的 id 欄位。
    Ok((
        StatusCode::CREATED,
        Json(CreateRoomResponse { id: room.id }),
    ))
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct RoomDetails {
    pub id: String,
    pub category_room_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_label: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub online_count: Option<usize>,
}

#[derive(Default, serde::Deserialize)]
pub struct RoomSearch {
    #[serde(default)]
    q: String,
    #[serde(default)]
    labels: bool,
    #[serde(default)]
    popular: bool,
    #[serde(default)]
    category: String,
}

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

pub async fn list_rooms(
    State(state): State<AppState>,
    Query(search): Query<RoomSearch>,
) -> Result<Json<Vec<RoomDetails>>, StatusCode> {
    if search.q.len() > 200 || search.q.contains('\0') || search.popular && !search.q.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    if search.popular {
        let rooms = crate::rdi::rdi2001::api_service::implementation::popular(
            state.room_repository.as_ref(),
            &state.room_hub,
        )
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return Ok(Json(
            rooms
                .into_iter()
                .map(|ranked| RoomDetails {
                    id: ranked.room.id,
                    category_room_id: ranked.room.category_room_id,
                    category_label: ranked.room.category_label.filter(|_| search.labels),
                    name: ranked.room.name,
                    online_count: Some(ranked.online_count),
                })
                .collect(),
        ));
    }
    let rooms = crate::rdi::rdi2001::api_service::implementation::filtered(
        state.room_repository.as_ref(),
        &search.q,
        &search.category,
    )
    .await
    .map_err(|error| match error {
        crate::rdi::rdi2001::api_service::implementation::DirectoryError::InvalidQuery => {
            StatusCode::BAD_REQUEST
        }
        crate::rdi::rdi2001::api_service::implementation::DirectoryError::Store(_) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    })?;
    Ok(Json(
        rooms
            .into_iter()
            .map(|room| RoomDetails {
                id: room.id,
                category_room_id: room.category_room_id,
                category_label: room.category_label.filter(|_| search.labels),
                name: room.name,
                online_count: None,
            })
            .collect(),
    ))
}

/// 歷史讀取須在每次 HTTP 請求重新驗證會員與房間排除狀態。
pub async fn room_history(
    State(state): State<AppState>,
    Extension(pool): Extension<SqlitePool>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::common::domain::ChatMessage>>, StatusCode> {
    crate::msg::msg2001::api_service::implementation::validate_id(&id)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let member = crate::sso::sso2001::api_router::session::active_member(&pool, &headers).await?;
    if crate::mbr::mbr2002::api_router::profile::initial(&pool, &member).await? {
        return Err(StatusCode::FORBIDDEN);
    }

    if crate::rom::rom2001::sql_service::room_access::is_excluded(&pool, &member, &id)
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

#[cfg(test)]
mod room_http_tests {
    use crate::rdi::rdi2001::api_router::directory::*;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    pub(crate) async fn fixture() -> (AppState, sqlx::SqlitePool) {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::common::database::migrate(&pool).await.unwrap();
        let state = crate::config::state::AppState::new(
            leptos_config::get_configuration(None)
                .unwrap()
                .leptos_options,
            Arc::new(
                crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(pool.clone()),
            ),
            Arc::new(
                crate::msg::msg2001::sql_service::messages::SqliteMessageRepository::new(
                    pool.clone(),
                ),
            ),
        );
        (state, pool)
    }

    #[tokio::test]
    async fn invalid_room_names_never_write() {
        let (state, pool) = fixture().await;
        for name in [
            "".to_string(),
            " \n\t".into(),
            "a\0b".into(),
            "x".repeat(201),
            "房".repeat(67),
        ] {
            let response = create_room(State(state.clone()), Json(CreateRoomRequest { name }))
                .await
                .into_response();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        }
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        pool.close().await;
    }

    #[tokio::test]
    async fn valid_room_returns_201_and_saved_id() {
        let (state, pool) = fixture().await;
        let name = " 房間 ".to_string();
        let response = create_room(State(state), Json(CreateRoomRequest { name: name.clone() }))
            .await
            .into_response();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let created: CreateRoomResponse = serde_json::from_slice(&body).unwrap();
        assert!(uuid::Uuid::parse_str(&created.id).is_ok());
        let row: (String, String) =
            sqlx::query_as("SELECT name, category_room_id FROM rooms WHERE id = ?1")
                .bind(created.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        // 保留原名稱；trim 只檢查是否全為空白。
        assert_eq!(row.0, name);
        assert_eq!(row.1, "default-category");
        pool.close().await;
    }

    #[tokio::test]
    async fn database_failure_is_not_created() {
        let (state, pool) = fixture().await;
        pool.close().await;
        let response = create_room(
            State(state.clone()),
            Json(CreateRoomRequest {
                name: "有效名稱".into(),
            }),
        )
        .await
        .into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        // 即使 DB 關閉，無效輸入仍應先被拒絕。
        let response = create_room(State(state), Json(CreateRoomRequest { name: " ".into() }))
            .await
            .into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn json_create_rejects_control_names_before_sqlite() {
        let (state, pool) = fixture().await;
        for name in ["房\n間", "房\t間", "房\r間", "\u{7f}"] {
            let response = create_room(
                State(state.clone()),
                Json(CreateRoomRequest { name: name.into() }),
            )
            .await
            .into_response();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        }
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM rooms")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        pool.close().await;
    }
}

#[cfg(test)]
mod room_details_tests {
    use crate::rdi::rdi2001::api_router::directory::*;
    use axum::extract::Path;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    async fn fixture() -> (AppState, sqlx::SqlitePool) {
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
    async fn list_rooms_returns_persisted_room() {
        let (state, pool) = fixture().await;
        let response = list_rooms(State(state), Query(RoomSearch::default()))
            .await
            .into_response();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap();
        let rooms: Vec<RoomDetails> = serde_json::from_slice(&body).unwrap();
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].id, "room-14");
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
mod category_tests {
    use crate::rdi::rdi2001::api_router::directory::*;
    #[tokio::test]
    async fn directory_filters_by_stable_code_even_when_labels_are_identical() {
        let (state, pool) =
            crate::rdi::rdi2001::api_router::directory::room_http_tests::fixture().await;
        for code in ["category-a", "category-b"] {
            sqlx::query(
                "INSERT INTO codemap(category,code,value) VALUES('room_category',?,'同名分類')",
            )
            .bind(code)
            .execute(&pool)
            .await
            .unwrap();
            sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?,?,?,'',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").bind(code).bind(code).bind(format!("房間{code}")).execute(&pool).await.unwrap();
        }
        let search: RoomSearch = serde_json::from_value(
            serde_json::json!({"q":"","labels":true,"category":"category-a"}),
        )
        .unwrap();
        let Json(rows) = list_rooms(State(state), Query(search)).await.unwrap();
        assert_eq!(
            rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            vec!["category-a"]
        );
    }
}

#[derive(serde::Serialize)]
pub struct CategoryDetails {
    code: String,
    label: String,
}

pub async fn room_categories(
    State(state): State<AppState>,
) -> Result<Json<Vec<CategoryDetails>>, StatusCode> {
    crate::rdi::rdi2001::api_service::implementation::categories(state.room_repository.as_ref())
        .await
        .map(|rows| {
            Json(
                rows.into_iter()
                    .map(|c| CategoryDetails {
                        code: c.code,
                        label: c.label,
                    })
                    .collect(),
            )
        })
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
}

#[cfg(test)]
mod popular_http_tests {
    use crate::rdi::rdi2001::api_router::directory::*;
    #[tokio::test]
    async fn popular_mode_is_limited_counted_and_preserves_legacy_json() {
        let (state, pool) =
            crate::rdi::rdi2001::api_router::directory::room_http_tests::fixture().await;
        for i in 0..112 {
            sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?1,'default-category',?2,'',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
                .bind(format!("r{i:02}")).bind(format!("房{i:02}")).execute(&pool).await.unwrap();
        }
        let _a = state.room_hub.member_joined("r11".into(), "a".into());
        let _a2 = state.room_hub.member_joined("r11".into(), "a".into());
        let _b = state.room_hub.member_joined("r11".into(), "b".into());
        let popular = list_rooms(
            State(state.clone()),
            Query(RoomSearch {
                popular: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .0;
        assert_eq!(popular.len(), 100);
        assert_eq!(popular[0].id, "r11");
        assert_eq!(popular[0].online_count, Some(2));
        let legacy = list_rooms(State(state.clone()), Query(RoomSearch::default()))
            .await
            .unwrap()
            .0;
        assert_eq!(legacy.len(), 112);
        assert!(
            !serde_json::to_string(&legacy)
                .unwrap()
                .contains("online_count")
        );
        assert_eq!(
            list_rooms(
                State(state.clone()),
                Query(RoomSearch {
                    popular: true,
                    q: "x".into(),
                    ..Default::default()
                })
            )
            .await
            .unwrap_err(),
            StatusCode::BAD_REQUEST
        );
        pool.close().await;
        assert_eq!(
            list_rooms(
                State(state),
                Query(RoomSearch {
                    popular: true,
                    ..Default::default()
                })
            )
            .await
            .unwrap_err(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}

/// 只允許已授權房間會員讀取該房間目前在線的顯示名稱。
pub async fn room_members(
    State(state): State<AppState>,
    Extension(pool): Extension<SqlitePool>,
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
    crate::msg::msg2001::api_router::socket::authorize_socket(&state, &pool, &headers, &id).await?;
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
mod roster_tests {
    use crate::rdi::rdi2001::api_router::directory::*;
    #[tokio::test]
    async fn roster_requires_room_access_and_exposes_only_online_names() {
        let (state, pool) =
            crate::rdi::rdi2001::api_router::directory::room_http_tests::fixture().await;
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES('roster','default-category','Roster','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('roster-u','roster','hash','roster@example.test','測試會員','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
        let token = "f".repeat(64);
        sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('roster-s','roster-u',?,unixepoch()+60)").bind(shared::auth::token_digest(&token)).execute(&pool).await.unwrap();
        assert_eq!(
            room_members(
                State(state.clone()),
                Extension(pool.clone()),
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
                Extension(pool),
                Path("roster".into()),
                headers
            )
            .await
            .unwrap_err(),
            StatusCode::FORBIDDEN
        );
    }
}
