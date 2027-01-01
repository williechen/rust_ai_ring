use crate::common::member_access::{AccessError, MemberAccessState};
use crate::common::sql_mapper::room_message::RoomRepository;
use crate::common::web::room_path::canonical_room_id;
use axum::extract::Request;
use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;

/// 房間導覽使用的房間資料與已注入的會員身分介面。
#[derive(Clone)]
pub struct RoomAdmissionState {
    pub db: sqlx::SqlitePool,
    pub rooms: std::sync::Arc<dyn RoomRepository>,
    pub access: MemberAccessState,
}

impl RoomAdmissionState {
    /// 讀取該會員、該房間的排除狀態。
    async fn excluded(&self, member: &str, room: &str) -> Result<bool, sqlx::Error> {
        crate::msg::msg2001::sql_service::room_access::is_excluded(&self.db, member, room).await
}

/// 驗證目前會員工作階段，尚未完成首次密碼設定時拒絕受保護操作。
pub async fn require_member(
    State(access): State<MemberAccessState>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let user = access
        .identity
        .active_member(request.headers())
        .await
        .map_err(AccessError::http_status)?;
    if access
        .password
        .requires_change(&user)
        .await
        .map_err(AccessError::http_status)?
    {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(next.run(request).await)
}

/// 只有瀏覽器房間導覽會重新導向；WebSocket 與寫入介面仍保留 401。
pub async fn require_room_member(
     State(state): State<RoomAdmissionState>,
    request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // `nest` 會移除模組前綴；以完整網址解析房間識別碼。
    let path = request
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map_or_else(|| request.uri(), |original| &original.0)
        .path()
        .to_owned();
    match state
        .access
        .identity
        .active_member(request.headers())
        .await
         .map_err(AccessError::http_status)
    {
        Ok(member) => {
            use crate::msg::msg2001::api_service::room_entry::{self, RoomEntryError};
            let id = canonical_room_id(&path);
            let excluded = state.excluded(&member, id.as_deref().unwrap_or_default());
            match room_entry::authorize_room_entry(
                state.rooms.as_ref(),
                id.as_deref(),
                state.access.password.requires_change(&member),
                excluded,
            )
            .await
            {
                Ok(()) => Ok(next.run(request).await),
                Err(RoomEntryError::PasswordChangeRequired) => {
                    Ok(Redirect::to("/sso/sso2002/index").into_response())
                }
                Err(RoomEntryError::Missing) => Err(StatusCode::NOT_FOUND),
                Err(RoomEntryError::Excluded) => {
                    Ok((StatusCode::FORBIDDEN, "您已被此聊天室排除，無法進入。").into_response())
                }
                Err(RoomEntryError::Store) => Err(StatusCode::SERVICE_UNAVAILABLE),
            }
        }
        Err(StatusCode::UNAUTHORIZED) => {
            let id = canonical_room_id(&path).ok_or(StatusCode::UNAUTHORIZED)?;
            Ok(
                Redirect::to(&format!("/sso/sso2001/index?next=/msg/msg2001/room/{id}"))
                    .into_response(),
            )
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
fn room_admission(db: sqlx::SqlitePool) -> RoomAdmissionState {
    RoomAdmissionState {
        access: crate::config::composition::member_access(db.clone()),
        rooms: std::sync::Arc::new(
            crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(db.clone()),
        ),
        db,
    }
}

#[cfg(test)]
mod tests {

    use crate::msg::msg2001::api_router::authorization::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use axum::routing::get;
    use tower::ServiceExt;

    #[tokio::test]
    async fn excluded_member_cannot_enter_but_public_listing_stays_public() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::common::database::migrate(&db).await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?,'default-category','ACL','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .bind(&id).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('u45','u45','hash','u45@example.test','Member','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&db).await.unwrap();
        let token = "d".repeat(64);
        sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('s45','u45',?,unixepoch()+60)")
            .bind(shared::auth::token_digest(&token)).execute(&db).await.unwrap();
        let app = Router::new()
            .route("/msg/msg2001/room/{room_id}", get(|| async { "ROOM" }))
            .route_layer(axum::middleware::from_fn_with_state(
                 room_admission(db.clone()),
                require_room_member,
            ))
            .route("/rdi/rdi2001/rat/list-room", get(|| async { "PUBLIC" }));
        for excluded in [false, true, false] {
            sqlx::query("DELETE FROM mbr_exclude WHERE mbr_user_id='u45'")
                .execute(&db)
                .await
                .unwrap();
            if excluded {
                sqlx::query(
                    "INSERT INTO mbr_exclude(id,mbr_user_id,room_id) VALUES('e45','u45',?)",
                )
                .bind(&id)
                .execute(&db)
                .await
                .unwrap();
            }
            let response = app
                .clone()
                .oneshot(
                    Request::get(format!("/msg/msg2001/room/{id}"))
                        .header("cookie", format!("chat_session={token}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                if excluded {
                    StatusCode::FORBIDDEN
                } else {
                    StatusCode::OK
                }
            );
            assert_eq!(
                app.clone()
                    .oneshot(
                        Request::get("/rdi/rdi2001/rat/list-room")
                            .body(Body::empty())
                            .unwrap()
                    )
                    .await
                    .unwrap()
                    .status(),
                StatusCode::OK
            );
        }
        db.close().await;
    }
}

#[cfg(test)]
mod room_return_tests {
    use crate::msg::msg2001::api_router::authorization::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use axum::routing::get;
    use tower::ServiceExt;

    #[tokio::test]
    async fn anonymous_room_link_redirects_but_invalid_room_id_is_rejected() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let app = Router::new()
            .route(
                "/msg/msg2001/room/{room_id}",
                get(|| async { StatusCode::OK }),
            )
            .route_layer(axum::middleware::from_fn_with_state(
                room_admission(db.clone()),
                require_room_member,
            ));
        let id = uuid::Uuid::new_v4();
        let response = app
            .clone()
            .oneshot(
                Request::get(format!("/msg/msg2001/room/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers()["location"],
            format!("/sso/sso2001/index?next=/msg/msg2001/room/{id}")
        );
        let bad = app
            .oneshot(
                Request::get("/msg/msg2001/room/not-a-uuid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    }
}

#[cfg(test)]
mod room_page_requires_active_sqlite_session_cases {
    use crate::msg::msg2001::api_router::authorization::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use axum::http::StatusCode;
    use axum::routing::get;
    use sha2::Digest;
    use sha2::Sha256;
    use tower::ServiceExt;

    #[tokio::test]
    async fn room_page_requires_active_sqlite_session() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261018073931_create_auth_user.sql"
        ))
        .execute(&db)
        .await
        .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261020152737_mbr_sessions.sql"
        ))
        .execute(&db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO mbr_user (id,user_acnt,user_pd,user_email,user_name,user_status,user_sexy,user_birthday,is_init_pd,created_at,updated_at) VALUES ('m1','member','unused','m1@example.test','Member','active','', '2000-01-01',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&db).await.unwrap();
        let token = "a".repeat(64);
        let hash = Sha256::digest(token.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('s1','m1',?1,unixepoch()+60)")
            .bind(hash).execute(&db).await.unwrap();
        let app = Router::new()
            .route(
                "/msg/msg2001/room/{room_id}",
                get(|| async { StatusCode::OK }),
            )
            .route_layer(axum::middleware::from_fn_with_state(
                crate::config::composition::member_access(db.clone()),
                require_member,
            ));
        for (cookie, expected) in [
            (None, StatusCode::UNAUTHORIZED),
            (
                Some("chat_session=invalid".to_owned()),
                StatusCode::UNAUTHORIZED,
            ),
            (Some(format!("chat_session={token}")), StatusCode::OK),
        ] {
            let mut request = Request::get("/msg/msg2001/room/real-room");
            if let Some(value) = cookie {
                request = request.header("cookie", value);
            }
            let response = app
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), expected);
        }
        sqlx::query("UPDATE mbr_session SET expires_at=unixepoch()-1 WHERE id='s1'")
            .execute(&db)
            .await
            .unwrap();
        let expired = app
            .oneshot(
                Request::get("/msg/msg2001/room/real-room")
                    .header("cookie", format!("chat_session={token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn anonymous_create_is_rejected_while_public_list_is_available() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::common::database::migrate(&db).await.unwrap();
        let state = crate::config::state::AppState::new(
            leptos_config::get_configuration(None)
                .unwrap()
                .leptos_options,
            std::sync::Arc::new(
                crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(db.clone()),
            ),
            std::sync::Arc::new(
                crate::msg::msg2001::sql_service::messages::SqliteMessageRepository::new(
                    db.clone(),
                ),
            ),
        );
        let room_create =
            axum::routing::post(crate::rom::rom2001::api_router::create::create_room_api)
                .with_state(crate::config::composition::room_create_http_state(
                    db.clone(),
                ));
        let app = Router::new()
            .route(
                "/rdi/rdi2001/rat/list-room",
                get(crate::rdi::rdi2001::api_router::directory::list_rooms),
            )
            .route("/rom/rom2001/rat/create-room/api", room_create)
            .with_state(state);

        let anonymous = app
            .clone()
            .oneshot(
                Request::post("/rom/rom2001/rat/create-room/api")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"name":"anonymous"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(count, 0);

        let public = app
            .oneshot(
                Request::get("/rdi/rdi2001/rat/list-room")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(public.status(), StatusCode::OK);
        db.close().await;
    }
}

#[cfg(test)]
mod existing_room_gate_tests {
    use crate::msg::msg2001::api_router::authorization::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use axum::routing::get;
    use tower::ServiceExt;

    #[tokio::test]
    async fn signed_in_room_navigation_rejects_missing_and_allows_saved_room() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::common::database::migrate(&db).await.unwrap();
        let room_id = uuid::Uuid::new_v4().to_string();
        let missing_id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at)
            VALUES(?1,'default-category','實際房間','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)",
        )
        .bind(&room_id)
        .execute(&db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO mbr_user
            (id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at)
            VALUES('day44-user','day44','hash','day44@example.invalid','Member','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&db).await.unwrap();
        let token = "a".repeat(64);
        sqlx::query(
            "INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at)
            VALUES('day44-session','day44-user',?1,unixepoch()+60)",
        )
        .bind(shared::auth::token_digest(&token))
        .execute(&db)
        .await
        .unwrap();
        let app = Router::new()
            .route(
                "/msg/msg2001/room/{room_id}",
                get(|| async { StatusCode::OK }),
            )
            .route_layer(axum::middleware::from_fn_with_state(
                room_admission(db.clone()),
                require_room_member,
            ));
        for (id, expected) in [
            (&room_id, StatusCode::OK),
            (&missing_id, StatusCode::NOT_FOUND),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::get(format!("/msg/msg2001/room/{id}"))
                        .header("cookie", format!("chat_session={token}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), expected, "{id}");
        }
        let anonymous = app
            .clone()
            .oneshot(
                Request::get(format!("/msg/msg2001/room/{room_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            anonymous.headers()["location"],
            format!("/sso/sso2001/index?next=/msg/msg2001/room/{room_id}")
        );
        sqlx::query("UPDATE mbr_user SET is_init_pd=TRUE WHERE id='day44-user'")
            .execute(&db)
            .await
            .unwrap();
        let mandatory_change = app
            .oneshot(
                Request::get(format!("/msg/msg2001/room/{room_id}"))
                    .header("cookie", format!("chat_session={token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(mandatory_change.status(), StatusCode::SEE_OTHER);
        assert_eq!(mandatory_change.headers()["location"], "/sso/sso2002/index");
        db.close().await;
    }
}
