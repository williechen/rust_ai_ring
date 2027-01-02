use crate::config::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;

#[cfg(test)]
use uuid::Uuid;

pub use crate::evi::evi1001::api_service::IngestTokens;
use crate::evi::evi1001::sql_mapper::PersistOutcome;
#[cfg(test)]
use sqlx::PgPool;
#[cfg(test)]
use std::sync::Arc;

pub use crate::evi::evi1001::api_dto::EventInput;

pub(crate) fn single_authorization(headers: &HeaderMap) -> Option<&str> {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let first = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        return None;
    }
    Some(first)
}

pub(crate) fn outcome_status(value: PersistOutcome) -> StatusCode {
    match value {
        PersistOutcome::Stored => StatusCode::CREATED,
        PersistOutcome::AlreadyExists => StatusCode::OK,
        PersistOutcome::IdentityConflict => StatusCode::CONFLICT,
    }
}

pub async fn ingest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(event): Json<EventInput>,
) -> StatusCode {
    use crate::evi::evi1001::api_service::{IngestError, receive};
    use crate::evi::evi1001::sql_service::events::PgEventWriter;

    match receive(
        &PgEventWriter(&state.pool),
        &state.tokens,
        single_authorization(&headers).unwrap_or(""),
        &event,
    )
    .await
    {
        Ok(outcome) => outcome_status(outcome),
        Err(IngestError::Invalid) => StatusCode::BAD_REQUEST,
        Err(IngestError::Unauthorized) => StatusCode::UNAUTHORIZED,
        Err(IngestError::Unavailable) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

#[cfg(test)]
mod tests {
    use crate::evi::evi1001::api_router::ingestion::*;
    use crate::evi::evi1001::api_service::input::valid_event;
    use PersistOutcome::*;

    #[test]
    fn nil_event_id_is_not_accepted() {
        let invalid = EventInput {
            occurred_at: None,
            schema_version: 1,
            event_id: Uuid::nil(),
            source_app: "web_chat".into(),
            event_type: "chat.message.persisted".into(),
        };
        assert!(!valid_event(&invalid));
        let valid = EventInput {
            event_id: Uuid::new_v4(),
            ..invalid
        };
        assert!(valid_event(&valid));
    }

    #[test]
    fn rejects_bad_source_version_and_event_type() {
        let mut input = EventInput {
            occurred_at: None,
            schema_version: 1,
            event_id: Uuid::new_v4(),
            source_app: "web_chat".into(),
            event_type: "chat.message.persisted".into(),
        };
        assert!(valid_event(&input));
        input.source_app = "invalid_source".into();
        assert!(!valid_event(&input));
        input.source_app = "desktop_pet".into();
        input.schema_version = 2;
        assert!(!valid_event(&input));
        input.schema_version = 1;
        input.event_type = "   ".into();
        assert!(!valid_event(&input));
    }

    #[test]
    fn existing_event_validation_rejects_whitespace() {
        let event = EventInput {
            occurred_at: None,
            schema_version: 1,
            event_id: Uuid::new_v4(),
            source_app: "web_chat".into(),
            event_type: " chat.message.persisted".into(),
        };
        assert!(!valid_event(&event));
    }

    #[test]
    fn token_must_match_the_claimed_source() {
        let tokens = IngestTokens {
            chat: "chat-secret".into(),
            pet: "pet-secret".into(),
        };
        assert!(tokens.authorized("web_chat", "Bearer chat-secret"));
        assert!(tokens.authorized("desktop_pet", "Bearer pet-secret"));
        assert!(!tokens.authorized("desktop_pet", "Bearer chat-secret"));
        assert!(!tokens.authorized("web_chat", "Bearer "));
        assert!(!tokens.authorized("web_chat", "chat-secret"));
    }

    #[test]
    fn persist_outcomes_have_distinct_http_codes() {
        assert_eq!(outcome_status(Stored), StatusCode::CREATED);
        assert_eq!(outcome_status(AlreadyExists), StatusCode::OK);
        assert_eq!(outcome_status(IdentityConflict), StatusCode::CONFLICT);
    }
}

#[cfg(feature = "postgres-integration")]
#[sqlx::test(migrations = "./migrations")]
pub(crate) async fn live_router_requires_person_session_not_source_token(pool: PgPool) {
    use axum::body::Body;
    use axum::body::to_bytes;
    use axum::http::Request;
    use axum::http::header;
    use sha2::Digest;
    use sha2::Sha256;
    use tower::ServiceExt;

    let digest = |s: &str| {
        Sha256::digest(s.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let user_id = crate::sso::sso1001::api_service::bootstrap::ensure_default(&pool)
        .await
        .unwrap();
    // 僅在隔離測試資料庫建立已完成首次改密碼的工作階段測試資料。
    // 正式密碼變更仍須經過受保護的 HTTP 入口。
    sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
        .bind(&user_id)
        .execute(&pool)
        .await
        .unwrap();
    let password_hash: String = sqlx::query_scalar("SELECT user_pd FROM uac_user WHERE id=$1")
        .bind(&user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let raw = "a".repeat(64);
    sqlx::query(
        "INSERT INTO uac_login_session
         (token_hash,user_id,credential_fingerprint,restricted,expires_at)
         VALUES ($1,$2,$3,FALSE,floor(extract(epoch from now()))::bigint+1800)",
    )
    .bind(digest(&raw))
    .bind(&user_id)
    .bind(digest(&password_hash))
    .execute(&pool)
    .await
    .unwrap();

    let event = EventInput {
        occurred_at: None,
        schema_version: 1,
        event_id: Uuid::new_v4(),
        source_app: "web_chat".into(),
        event_type: "chat.message.persisted".into(),
    };
    assert_eq!(
        crate::evi::evi1001::sql_service::events::persist_event(&pool, &event)
            .await
            .unwrap(),
        PersistOutcome::Stored
    );

    let app = crate::routes(
        AppState::new(
            pool.clone(),
            Arc::new(IngestTokens {
                chat: "fixture-chat-only".into(),
                pet: "fixture-pet-only".into(),
            }),
        ),
        &leptos_config::LeptosOptions::builder()
            .output_name("rust_ai_analytics")
            .build(),
    );

    let path = "/rpt/rpt1001/rat/read-event-summary/web_chat/chat.message.persisted";
    for token in ["fixture-chat-only", "fixture-pet-only"] {
        let denied = app
            .clone()
            .oneshot(
                Request::get(path)
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
    }
    let cookie = format!("analytics_session={raw}");
    let ok = app
        .clone()
        .oneshot(
            Request::get(path)
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    assert!(ok.headers().contains_key(header::SET_COOKIE)); // 活動續期
    let body = to_bytes(ok.into_body(), 8192).await.unwrap();
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["source_app"], "web_chat");
    assert_eq!(rows[0]["event_type"], "chat.message.persisted");
    assert_eq!(rows[0]["total"], 1);

    // 同一已登入人員仍需通過事件類型校驗。
    let bad = app
        .clone()
        .oneshot(
            Request::get("/rpt/rpt1001/rat/read-event-summary/web_chat/%20")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    // 登出、密碼變更及停用帳號，都由相同工作階段轉接器拒絕失效憑證。
    sqlx::query("DELETE FROM uac_login_session WHERE token_hash=$1")
        .bind(digest(&raw))
        .execute(&pool)
        .await
        .unwrap();
    let revoked = app
        .oneshot(
            Request::get(path)
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoked.status(), StatusCode::UNAUTHORIZED);
}

#[cfg(all(test, feature = "postgres-integration"))]
mod daily_ingest_tests {
    use crate::evi::evi1001::api_router::ingestion::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[sqlx::test(migrations = "./migrations")]
    async fn dated_machine_event_is_accepted_without_using_receive_date(pool: PgPool) {
        let state = AppState::new(
            pool,
            Arc::new(IngestTokens {
                chat: "fixture-chat".into(),
                pet: "fixture-pet".into(),
            }),
        );
        let response=crate::routes(state, &leptos_config::LeptosOptions::builder().output_name("rust_ai_analytics").build()).oneshot(Request::post("/evi/evi1001/rat/create-event").header("content-type","application/json").header("authorization","Bearer fixture-chat")
           .body(Body::from(format!(r#"{{"schema_version":1,"event_id":"{}","source_app":"web_chat","event_type":"message.persisted","occurred_at":"2026-11-08T23:59:59Z"}}"#,Uuid::new_v4()))).unwrap()).await.unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
    }
}

#[cfg(all(test, feature = "postgres-integration"))]
mod timestamp_identity_tests {
    use crate::evi::evi1001::api_router::ingestion::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[sqlx::test(migrations = "./migrations")]
    async fn timestamp_is_validated_and_part_of_persistent_identity(pool: PgPool) {
        let state = AppState::new(
            pool.clone(),
            Arc::new(IngestTokens {
                chat: "fixture-chat".into(),
                pet: "fixture-pet".into(),
            }),
        );
        let app = crate::routes(
            state,
            &leptos_config::LeptosOptions::builder()
                .output_name("rust_ai_analytics")
                .build(),
        );
        let id = Uuid::new_v4();
        for (time, expected) in [
            (Some("2026-11-08T23:59:59Z"), 201),
            (Some("2026-11-08T23:59:59.000000Z"), 200),
            (Some("2026-11-09T00:00:00Z"), 409),
            (None, 409),
        ] {
            let mut body = serde_json::json!({"schema_version":1,"event_id":id,"source_app":"web_chat","event_type":"message.persisted"});
            if let Some(time) = time {
                body["occurred_at"] = time.into();
            }
            let response = app
                .clone()
                .oneshot(
                    Request::post("/evi/evi1001/rat/create-event")
                        .header("content-type", "application/json")
                        .header("authorization", "Bearer fixture-chat")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status().as_u16(), expected);
        }
        for time in ["2026-02-30T00:00:00Z", "now", "2026-11-08T25:00:00Z"] {
            let body = serde_json::json!({"schema_version":1,"event_id":Uuid::new_v4(),"source_app":"web_chat","event_type":"message.persisted","occurred_at":time});
            let response = app
                .clone()
                .oneshot(
                    Request::post("/evi/evi1001/rat/create-event")
                        .header("content-type", "application/json")
                        .header("authorization", "Bearer fixture-chat")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        }
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM product_events")
                .fetch_one(&pool)
                .await
                .unwrap(),
            1
        );
    }
}
