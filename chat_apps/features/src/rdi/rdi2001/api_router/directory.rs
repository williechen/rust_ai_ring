use crate::common::contract::CreateRoomRequest;
use crate::common::contract::CreateRoomResponse;
use crate::common::contract::RoomDetails;
use crate::config::state::AppState;
use axum::Json;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;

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

    #[tokio::test]
    async fn list_rooms_returns_persisted_room() {
        let (state, pool) = fixture().await;
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES('room-14','default-category','第十四天房間','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&pool).await.unwrap();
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
