use argon2::Argon2;
use argon2::PasswordHash;
use argon2::PasswordHasher;
use argon2::PasswordVerifier;
use axum::Router;
use axum::body::Body;
use axum::body::to_bytes;
use axum::http::Request;
use axum::http::StatusCode;
use shared::auth::token_digest;
use tower::ServiceExt;

async fn send(
    app: Router,
    path: &str,
    body: Option<String>,
    cookie: &str,
) -> axum::response::Response {
    let mut req = Request::builder()
        .method(if body.is_some() { "POST" } else { "GET" })
        .uri(path)
        .header("cookie", cookie)
        .header("origin", "http://127.0.0.1:3000");
    if body.is_some() {
        req = req.header("content-type", "application/x-www-form-urlencoded");
    }
    app.oneshot(req.body(Body::from(body.unwrap_or_default())).unwrap())
        .await
        .unwrap()
}

async fn fixture() -> (sqlx::SqlitePool, Router, String) {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    chat_features::common::database::migrate(&pool)
        .await
        .unwrap();
    let hash = Argon2::default()
        .hash_password(b"member-password")
        .unwrap()
        .to_string();
    for id in ["self-member", "other-member"] {
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES(?1,?1,?2,?1||'@example.test',?1,'active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").bind(id).bind(&hash).execute(&pool).await.unwrap();
    }
    for (id, name) in [
        ("member-room-create", "建立聊天室"),
        ("member-profile-update", "修改本人資料"),
        ("member-password-update", "修改本人密碼"),
    ] {
        sqlx::query("INSERT INTO mbr_perm(id,perm_name,perm_status,created_at,updated_at) VALUES(?1,?2,'active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP) ON CONFLICT DO NOTHING").bind(id).bind(name).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user_perm(user_id,perm_id,perm_filter,created_at) VALUES('self-member',?1,'allow',CURRENT_TIMESTAMP)").bind(id).execute(&pool).await.unwrap();
    }
    let raw = "a".repeat(64);
    sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('fixture-session','self-member',?1,unixepoch()+600)").bind(token_digest(&raw)).execute(&pool).await.unwrap();
    let room = chat_features::rom::rom2001::api_router::create::routes(
        chat_features::config::composition::room_create_http_state(pool.clone()),
    )
    .merge(
        chat_features::rom::rom2001::api_router::owned_rooms::routes(
            pool.clone(),
            std::sync::Arc::new(
                chat_features::sso::sso2001::api_router::session::SqliteMemberIdentity(
                    pool.clone(),
                ),
            ),
            std::sync::Arc::new(
                chat_features::mbr::mbr2002::sql_service::member_profile::SqlitePasswordStatus(
                    pool.clone(),
                ),
            ),
        ),
    );
    let app = Router::new()
        .nest(
            "/sso/sso2001",
            chat_features::sso::sso2001::api_router::signin::routes(pool.clone()),
        )
        .nest(
            "/sso/sso2002",
            chat_features::sso::sso2002::api_router::password::routes(
                pool.clone(),
                chat_features::config::composition::member_identity(pool.clone()),
                chat_features::config::composition::member_checks(),
            ),
        )
        .nest(
            "/mbr/mbr2002",
            chat_features::mbr::mbr2002::api_router::account::routes(
                pool.clone(),
                chat_features::config::composition::member_identity(pool.clone()),
            )
            .merge(chat_features::mbr::mbr2002::api_router::profile::routes(
                pool.clone(),
                chat_features::config::composition::member_profile_store(pool.clone()),
                chat_features::config::composition::member_identity(pool.clone()),
            )),
        )
        .nest("/rom/rom2001", room);
    (pool, app, format!("chat_session={raw}"))
}

fn csrf(cookie: &str, operation: &str) -> String {
    token_digest(&format!(
        "{operation}:{}",
        cookie.strip_prefix("chat_session=").unwrap()
    ))
}

#[tokio::test]
async fn self_profile_is_separate_and_cannot_target_another_member() {
    let (pool, app, cookie) = fixture().await;
    assert_eq!(
        send(app.clone(), "/mbr/mbr2002/profile", None, &cookie)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        send(
            app.clone(),
            "/mbr/mbr2002/profile?user_id=other-member",
            None,
            &cookie
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let payload = format!(
        "display_name=Changed&email=changed%40example.test&csrf={}",
        csrf(&cookie, "member-profile")
    );
    assert_eq!(
        send(
            app.clone(),
            "/mbr/mbr2002/rat/update-profile",
            Some(format!("{payload}&user_id=other-member")),
            &cookie
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let unchanged: String =
        sqlx::query_scalar("SELECT user_name FROM mbr_user WHERE id='other-member'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(unchanged, "other-member");
    assert_eq!(
        send(
            app.clone(),
            "/mbr/mbr2002/rat/update-profile",
            Some(payload.clone()),
            &cookie
        )
        .await
        .status(),
        StatusCode::OK
    );
    let name: String = sqlx::query_scalar("SELECT user_name FROM mbr_user WHERE id='self-member'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Changed");
    sqlx::query("UPDATE mbr_user_perm SET perm_filter='deny' WHERE user_id='self-member' AND perm_id='member-profile-update'").execute(&pool).await.unwrap();
    assert_eq!(
        send(
            app.clone(),
            "/mbr/mbr2002/rat/update-profile",
            Some(payload),
            &cookie
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(app, "/sso/sso2002/index", None, &cookie)
            .await
            .status(),
        StatusCode::OK,
        "profile deny must not remove password action"
    );
}

#[tokio::test]
async fn room_creation_requires_action_and_deny_leaves_no_room() {
    let (pool, app, cookie) = fixture().await;
    sqlx::query("UPDATE mbr_user_perm SET perm_filter='deny' WHERE user_id='self-member' AND perm_id='member-room-create'").execute(&pool).await.unwrap();
    let form = format!("name=Forbidden&csrf={}", csrf(&cookie, "create-room"));
    assert_eq!(
        send(
            app.clone(),
            "/rom/rom2001/rat/create-room",
            Some(form),
            &cookie
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let response = send(
        app.clone(),
        "/mbr/mbr2002/rat/read-capabilities",
        None,
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 65536).await.unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["create_room"], false);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM rooms")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let body = to_bytes(
        send(app, "/mbr/mbr2002/index", None, &cookie)
            .await
            .into_body(),
        65536,
    )
    .await
    .unwrap();
    // 頁面樣式的選擇器也含 action 字串，只核對實際表單。
    assert!(
        !String::from_utf8_lossy(&body)
            .contains("<form method=\"post\" action=\"/rom/rom2001/rat/create-room\"")
    );
}

#[tokio::test]
async fn password_change_is_self_only_csrf_checked_salted_and_revokes_sessions() {
    let (pool, app, cookie) = fixture().await;
    let form = format!(
        "current_password=member-password&new_password=changed-password&confirm_password=changed-password&csrf={}",
        csrf(&cookie, "member-password")
    );
    assert_eq!(
        send(
            app.clone(),
            "/sso/sso2002/rat/update-password",
            Some(format!("{form}&user_id=other-member")),
            &cookie
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        send(
            app.clone(),
            "/sso/sso2002/rat/update-password",
            Some(form.replace(&csrf(&cookie, "member-password"), "wrong")),
            &cookie
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(
            app.clone(),
            "/sso/sso2002/rat/update-password",
            Some(form),
            &cookie
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    let hash: String = sqlx::query_scalar("SELECT user_pd FROM mbr_user WHERE id='self-member'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    Argon2::default()
        .verify_password(b"changed-password", &PasswordHash::new(&hash).unwrap())
        .unwrap();
    let other: String = sqlx::query_scalar("SELECT user_pd FROM mbr_user WHERE id='other-member'")
        .fetch_one(&pool)
        .await
        .unwrap();
    Argon2::default()
        .verify_password(b"member-password", &PasswordHash::new(&other).unwrap())
        .unwrap();
    assert_eq!(
        send(app, "/sso/sso2002/index", None, &cookie)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn member_roles_union_overrides_and_disabled_definitions() {
    let (pool, _, cookie) = fixture().await;
    sqlx::query("DELETE FROM mbr_user_perm WHERE user_id='self-member'")
        .execute(&pool)
        .await
        .unwrap();
    for (role, perm) in [
        ("role-a", "member-room-create"),
        ("role-b", "member-profile-update"),
    ] {
        sqlx::query("INSERT INTO mbr_role(id,role_name,role_status,created_at,updated_at) VALUES(?1,?1,'active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").bind(role).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user_role(user_id,role_id,created_at) VALUES('self-member',?1,CURRENT_TIMESTAMP)").bind(role).execute(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO mbr_role_perm(role_id,perm_id,created_at) VALUES(?1,?2,CURRENT_TIMESTAMP)",
        )
        .bind(role)
        .bind(perm)
        .execute(&pool)
        .await
        .unwrap();
    }
    use chat_features::common::member_access::CREATE_ROOM_ACTION as ROOM;
    use chat_features::common::member_access::PASSWORD_ACTION as PASSWORD;
    use chat_features::mbr::mbr2002::api_router::profile::PROFILE;
    use chat_features::mbr::mbr2002::api_router::profile::allowed;
    assert!(allowed(&pool, "self-member", ROOM).await.unwrap());
    assert!(allowed(&pool, "self-member", PROFILE).await.unwrap());
    assert!(!allowed(&pool, "self-member", PASSWORD).await.unwrap());
    sqlx::query("INSERT INTO mbr_user_perm(user_id,perm_id,perm_filter,created_at) VALUES('self-member','member-room-create','deny',CURRENT_TIMESTAMP)").execute(&pool).await.unwrap();
    assert!(!allowed(&pool, "self-member", ROOM).await.unwrap());
    sqlx::query("DELETE FROM mbr_user_perm WHERE user_id='self-member'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(allowed(&pool, "self-member", ROOM).await.unwrap());
    sqlx::query("UPDATE mbr_role SET role_status='inactive' WHERE id='role-a'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!allowed(&pool, "self-member", ROOM).await.unwrap());
    sqlx::query("UPDATE mbr_perm SET perm_status='inactive' WHERE id='member-profile-update'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!allowed(&pool, "self-member", PROFILE).await.unwrap());
    assert!(cookie.starts_with("chat_session="));
}

#[tokio::test]
async fn mandatory_change_cannot_be_bypassed_and_next_login_opens_account() {
    let (pool, app, cookie) = fixture().await;
    sqlx::query("UPDATE mbr_user SET is_init_pd=TRUE WHERE id='self-member'")
        .execute(&pool)
        .await
        .unwrap();
    let response = send(
        app.clone(),
        "/sso/sso2001/rat/create-session",
        Some("username=self-member&password=member-password".into()),
        &cookie,
    )
    .await;
    assert_eq!(response.headers()["location"], "/sso/sso2002/index");
    assert_eq!(
        send(app.clone(), "/mbr/mbr2002/index", None, &cookie)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE mbr_user_perm SET perm_filter='deny' WHERE user_id='self-member' AND perm_id='member-password-update'").execute(&pool).await.unwrap();
    assert_eq!(
        send(app.clone(), "/sso/sso2002/index", None, &cookie)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE mbr_user_perm SET perm_filter='allow' WHERE user_id='self-member' AND perm_id='member-password-update'").execute(&pool).await.unwrap();
    let form = format!(
        "current_password=member-password&new_password=changed-password&confirm_password=changed-password&csrf={}",
        csrf(&cookie, "member-password")
    );
    assert_eq!(
        send(
            app.clone(),
            "/sso/sso2002/rat/update-password",
            Some(form),
            &cookie
        )
        .await
        .status(),
        StatusCode::SEE_OTHER
    );
    let response = send(
        app,
        "/sso/sso2001/rat/create-session",
        Some("username=self-member&password=changed-password".into()),
        &cookie,
    )
    .await;
    assert_eq!(response.headers()["location"], "/mbr/mbr2002/index");
}

#[tokio::test]
async fn json_room_route_uses_same_action_and_csrf() {
    let (pool, app, cookie) = fixture().await;
    let app = app.merge(
        Router::new()
            .route(
                "/rom/rom2001/rat/create-room/api",
                axum::routing::post(
                    chat_features::rom::rom2001::api_router::create::create_room_api,
                ),
            )
            .with_state(chat_features::config::composition::room_create_http_state(
                pool.clone(),
            )),
    );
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
    for (token, expected) in [
        ("wrong".into(), StatusCode::FORBIDDEN),
        (csrf(&cookie, "create-room"), StatusCode::CREATED),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::post("/rom/rom2001/rat/create-room/api")
                    .header("cookie", &cookie)
                    .header("origin", "http://127.0.0.1:3000")
                    .header("content-type", "application/json")
                    .header("x-csrf-token", token)
                    .body(Body::from(r#"{"name":"Allowed"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        if expected == StatusCode::CREATED {
            let body = to_bytes(response.into_body(), 4096).await.unwrap();
            let created: chat_features::common::contract::CreateRoomResponse =
                serde_json::from_slice(&body).unwrap();
            assert!(uuid::Uuid::parse_str(&created.id).is_ok());
            let owner: String = sqlx::query_scalar(
                "SELECT mbr_user_id FROM mbr_room WHERE room_id=?1 AND room_role='owner'",
            )
            .bind(created.id)
            .fetch_one(&pool)
            .await
            .unwrap();
            assert_eq!(owner, "self-member");
        }
    }
    let created: (String, String) =
        sqlx::query_as("SELECT name, category_room_id FROM rooms WHERE name='Allowed'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(created, ("Allowed".into(), "default-category".into()));
    for name in ["", " \n\t", "a\0b", &"x".repeat(201), &"房".repeat(67)] {
        let response = app
            .clone()
            .oneshot(
                Request::post("/rom/rom2001/rat/create-room/api")
                    .header("cookie", &cookie)
                    .header("origin", "http://127.0.0.1:3000")
                    .header("content-type", "application/json")
                    .header("x-csrf-token", csrf(&cookie, "create-room"))
                    .body(Body::from(serde_json::json!({"name": name}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    sqlx::query("UPDATE mbr_user_perm SET perm_filter='deny' WHERE user_id='self-member' AND perm_id='member-room-create'").execute(&pool).await.unwrap();
    let response = app
        .clone()
        .oneshot(
            Request::post("/rom/rom2001/rat/create-room/api")
                .header("cookie", &cookie)
                .header("origin", "http://127.0.0.1:3000")
                .header("content-type", "application/json")
                .header("x-csrf-token", csrf(&cookie, "create-room"))
                .body(Body::from(r#"{"name":"Denied"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM rooms")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    pool.close().await;
    let unavailable = app
        .oneshot(
            Request::post("/rom/rom2001/rat/create-room/api")
                .header("cookie", &cookie)
                .header("origin", "http://127.0.0.1:3000")
                .header("content-type", "application/json")
                .header("x-csrf-token", csrf(&cookie, "create-room"))
                .body(Body::from(r#"{"name":"Unavailable"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unavailable.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn failed_session_revocation_rolls_password_back() {
    let (pool, app, cookie) = fixture().await;
    let before: String = sqlx::query_scalar("SELECT user_pd FROM mbr_user WHERE id='self-member'")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::raw_sql("CREATE TRIGGER fail_session_delete BEFORE DELETE ON mbr_session BEGIN SELECT RAISE(ABORT,'fixture revoke failure'); END;").execute(&pool).await.unwrap();
    let form = format!(
        "current_password=member-password&new_password=changed-password&confirm_password=changed-password&csrf={}",
        csrf(&cookie, "member-password")
    );
    assert_eq!(
        send(app, "/sso/sso2002/rat/update-password", Some(form), &cookie)
            .await
            .status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    let after: String = sqlx::query_scalar("SELECT user_pd FROM mbr_user WHERE id='self-member'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM mbr_session")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 1);
}

#[tokio::test]
async fn profile_get_renews_only_an_authorized_live_session() {
    use axum::http::header;

    let (pool, app, cookie) = fixture().await;
    // 將有效 Session 縮短到一分鐘，驗證真正的頁面請求會續期。
    sqlx::query("UPDATE mbr_session SET expires_at=unixepoch()+60 WHERE id='fixture-session'")
        .execute(&pool)
        .await
        .unwrap();
    let response = send(app.clone(), "/mbr/mbr2002/profile", None, &cookie).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let raw = cookie.strip_prefix("chat_session=").unwrap();
    let expected = format!("chat_session={raw}; HttpOnly; SameSite=Lax; Path=/; Max-Age=86400");
    assert_eq!(
        response
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|value| value.to_str().ok()),
        Some(expected.as_str())
    );
    let body = to_bytes(response.into_body(), 65536).await.unwrap();
    let html = String::from_utf8(body.to_vec()).unwrap();
    assert!(html.contains("修改本人資料"));
    assert!(html.contains("action=\"/mbr/mbr2002/rat/update-profile\""));
    assert!(html.contains("name=\"csrf\""));
    assert!(html.contains(&csrf(&cookie, "member-profile")));
    assert!(html.contains("儲存本人資料"));

    let remaining: i64 = sqlx::query_scalar(
        "SELECT expires_at-unixepoch() FROM mbr_session WHERE id='fixture-session'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!((86_390..=86_400).contains(&remaining));
    let stored_digest: String =
        sqlx::query_scalar("SELECT token_hash FROM mbr_session WHERE id='fixture-session'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored_digest, token_digest(raw));

    // 有效 Cookie 但被個人 deny：不能延長 SQLite，也不能發 Set-Cookie。
    sqlx::query("UPDATE mbr_session SET expires_at=unixepoch()+70 WHERE id='fixture-session'")
        .execute(&pool)
        .await
        .unwrap();
    let before_deny: i64 =
        sqlx::query_scalar("SELECT expires_at FROM mbr_session WHERE id='fixture-session'")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query(
        "UPDATE mbr_user_perm SET perm_filter='deny'
         WHERE user_id='self-member' AND perm_id='member-profile-update'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let denied = send(app.clone(), "/mbr/mbr2002/profile", None, &cookie).await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert!(!denied.headers().contains_key(header::SET_COOKIE));
    let after_deny: i64 =
        sqlx::query_scalar("SELECT expires_at FROM mbr_session WHERE id='fixture-session'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after_deny, before_deny);

    // 恢復授權但 Session 已過期：不能復活到期列。
    sqlx::query(
        "UPDATE mbr_user_perm SET perm_filter='allow'
         WHERE user_id='self-member' AND perm_id='member-profile-update'",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE mbr_session SET expires_at=unixepoch()-1 WHERE id='fixture-session'")
        .execute(&pool)
        .await
        .unwrap();
    let before_expired: i64 =
        sqlx::query_scalar("SELECT expires_at FROM mbr_session WHERE id='fixture-session'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let expired = send(app.clone(), "/mbr/mbr2002/profile", None, &cookie).await;
    assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);
    assert!(!expired.headers().contains_key(header::SET_COOKIE));
    let after_expired: i64 =
        sqlx::query_scalar("SELECT expires_at FROM mbr_session WHERE id='fixture-session'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after_expired, before_expired);

    let anonymous = send(app, "/mbr/mbr2002/profile", None, "").await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    assert!(!anonymous.headers().contains_key(header::SET_COOKIE));
}

#[tokio::test]
async fn profile_prefills_self_and_conflict_preserves_input_without_writes() {
    let (pool, app, cookie) = fixture().await;
    let response = send(app.clone(), "/mbr/mbr2002/profile", None, &cookie).await;
    let html = String::from_utf8(
        to_bytes(response.into_body(), 1_000_000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("value=\"self-member\""));
    assert!(html.contains("value=\"self-member@example.test\""));
    let response = send(
        app,
        "/mbr/mbr2002/rat/update-profile",
        Some(format!(
            "display_name=%3Cdraft%3E&email=other-member%40example.test&csrf={}",
            csrf(&cookie, "member-profile")
        )),
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let html = String::from_utf8(
        to_bytes(response.into_body(), 1_000_000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("Email 已被使用"));
    assert!(html.contains("&lt;draft&gt;"));
    assert!(!html.contains("value=\"<draft>\""));
    let name: String = sqlx::query_scalar("SELECT user_name FROM mbr_user WHERE id='self-member'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "self-member");
}
#[tokio::test]
async fn mbr2002_integration_001_profile_response_uses_committed_value() {
    let (pool, app, cookie) = fixture().await;
    sqlx::query(
        "CREATE TRIGGER profile_saved_value AFTER UPDATE OF user_name ON mbr_user \
         WHEN NEW.id='self-member' BEGIN \
         UPDATE mbr_user SET user_name='資料庫 & 已保存' WHERE id=NEW.id; END",
    )
    .execute(&pool)
    .await
    .unwrap();
    let response = send(
        app,
        "/mbr/mbr2002/rat/update-profile",
        Some(format!(
            "display_name=Input&email=stored%40example.test&csrf={}",
            csrf(&cookie, "member-profile")
        )),
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(response.into_body(), 1_000_000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("資料庫 &amp; 已保存"));
    assert!(!html.contains("value=\"Input\""));
    let saved: (String, String) =
        sqlx::query_as("SELECT user_name,user_email FROM mbr_user WHERE id='self-member'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        saved,
        ("資料庫 & 已保存".into(), "stored@example.test".into())
    );
}

#[tokio::test]
async fn invalid_profile_keeps_draft_and_status() {
    let (_, app, cookie) = fixture().await;
    let response = send(
        app,
        "/mbr/mbr2002/rat/update-profile",
        Some(format!(
            "display_name=Draft&email=invalid&csrf={}",
            csrf(&cookie, "member-profile")
        )),
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let html = String::from_utf8(
        to_bytes(response.into_body(), 1_000_000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("value=\"Draft\""));
    assert!(html.contains("請檢查顯示名稱與 Email 格式"));
}

#[tokio::test]
async fn rom2001_integration_021_new_room_has_a_durable_owner_and_is_listed_only_for_them() {
    let (pool, app, cookie) = fixture().await;
    let form = format!("name=OwnedFixture&csrf={}", csrf(&cookie, "create-room"));
    let response = send(
        app.clone(),
        "/rom/rom2001/rat/create-room",
        Some(form),
        &cookie,
    )
    .await;
    assert!(response.status().is_success() || response.status() == StatusCode::SEE_OTHER);
    let page = send(app.clone(), "/rom/rom2001/owned-rooms", None, &cookie).await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = to_bytes(page.into_body(), 128 * 1024).await.unwrap();
    assert!(String::from_utf8_lossy(&html).contains("OwnedFixture"));
    let owner:String=sqlx::query_scalar("SELECT a.mbr_user_id FROM mbr_room a JOIN rooms r ON r.id=a.room_id WHERE r.name='OwnedFixture' AND a.room_role='owner'").fetch_one(&pool).await.unwrap();
    assert_eq!(owner, "self-member");
    let other = "b".repeat(64);
    sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('other-session','other-member',?1,unixepoch()+600)")
        .bind(token_digest(&other)).execute(&pool).await.unwrap();
    let page = send(
        app.clone(),
        "/rom/rom2001/owned-rooms",
        None,
        &format!("chat_session={other}"),
    )
    .await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = to_bytes(page.into_body(), 128 * 1024).await.unwrap();
    assert!(!String::from_utf8_lossy(&html).contains("OwnedFixture"));
    assert_eq!(
        send(
            app.clone(),
            "/rom/rom2001/owned-rooms?member=other-member",
            None,
            &cookie,
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    sqlx::query("UPDATE mbr_user SET is_init_pd=TRUE WHERE id='self-member'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        send(app.clone(), "/rom/rom2001/owned-rooms", None, &cookie)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(app, "/rom/rom2001/owned-rooms", None, "")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn rom2001_integration_026_owner_search_filters_literal_names_without_leaking_rooms() {
    let (pool, app, cookie) = fixture().await;
    for name in ["AmberNotes", "Blue%Notes"] {
        let form = format!(
            "name={}&csrf={}",
            name.replace('%', "%25"),
            csrf(&cookie, "create-room")
        );
        let response = send(
            app.clone(),
            "/rom/rom2001/rat/create-room",
            Some(form),
            &cookie,
        )
        .await;
        assert!(response.status().is_success() || response.status() == StatusCode::SEE_OTHER);
    }
    let category: String =
        sqlx::query_scalar("SELECT code FROM codemap WHERE category='room_category' LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES('other-room',?1,'SecretNotes','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
        .bind(category).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO mbr_room(id,mbr_user_id,room_role,room_id,room_status) VALUES('other-room','other-member','owner','other-room','open')")
        .execute(&pool).await.unwrap();
    let response = send(
        app.clone(),
        "/rom/rom2001/owned-rooms?q=amber",
        None,
        &cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(response.into_body(), 128 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("AmberNotes"));
    assert!(!html.contains("Blue%Notes"));
    assert!(!html.contains("SecretNotes"));
    assert!(html.contains("name=\"q\""));
    let response = send(app.clone(), "/rom/rom2001/owned-rooms?q=%25", None, &cookie).await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(response.into_body(), 128 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("Blue%Notes"));
    assert!(!html.contains("AmberNotes"));
    let response = send(app, "/rom/rom2001/owned-rooms?q=Secret", None, &cookie).await;
    assert_eq!(response.status(), StatusCode::OK);
    let html = String::from_utf8(
        to_bytes(response.into_body(), 128 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(!html.contains("SecretNotes"));
}

async fn rom2001_file_fixture() -> (
    sqlx::SqlitePool,
    chat_features::rom::rom2001::sql_service::create::CreateRoomState,
    String,
    std::path::PathBuf,
) {
    let path = std::env::temp_dir().join(format!("rom2001-{}.sqlite", uuid::Uuid::new_v4()));
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .unwrap();
    chat_features::common::database::migrate(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('rom-member','rom-member','hash','rom@example.test','ROM','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO mbr_perm(id,perm_name,perm_status,created_at,updated_at) VALUES('member-room-create','建立聊天室','active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP) ON CONFLICT DO NOTHING")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO mbr_user_perm(user_id,perm_id,perm_filter,created_at) VALUES('rom-member','member-room-create','allow',CURRENT_TIMESTAMP)")
        .execute(&pool).await.unwrap();
    let digest = token_digest(&"c".repeat(64));
    sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('rom-session','rom-member',?1,unixepoch()+600)")
        .bind(&digest).execute(&pool).await.unwrap();
    let state = chat_features::config::composition::room_create_http_state(pool.clone()).store;
    (pool, state, digest, path)
}

#[tokio::test]
async fn rom2001_integration_022_owner_failure_rolls_back_and_committed_room_reopens() {
    let (pool, state, digest, path) = rom2001_file_fixture().await;
    sqlx::query("CREATE TRIGGER fail_room_owner BEFORE INSERT ON mbr_room BEGIN SELECT RAISE(FAIL,'owner failure'); END")
        .execute(&pool).await.unwrap();
    assert!(
        state
            .create(digest.clone(), "不應保存".into(), "default-category".into())
            .await
            .is_err()
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query("DROP TRIGGER fail_room_owner")
        .execute(&pool)
        .await
        .unwrap();
    let id = state
        .create(digest, " 持久房間 ".into(), "default-category".into())
        .await
        .unwrap();
    pool.close().await;
    let reopened =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    let saved: (String, String, String) = sqlx::query_as(
        "SELECT r.name,r.category_room_id,a.mbr_user_id FROM rooms r JOIN mbr_room a ON a.room_id=r.id AND a.room_role='owner' WHERE r.id=?1"
    ).bind(&id).fetch_one(&reopened).await.unwrap();
    assert_eq!(
        saved,
        (
            " 持久房間 ".into(),
            "default-category".into(),
            "rom-member".into()
        )
    );
    reopened.close().await;
    std::fs::remove_file(path).unwrap();
}

struct NotifyingRoomAction {
    ready: std::sync::Arc<tokio::sync::Notify>,
}

#[async_trait::async_trait]
impl chat_features::common::member_access::ActionCheck for NotifyingRoomAction {
    async fn allowed(
        &self,
        connection: &mut sqlx::SqliteConnection,
        member: &str,
        action: &str,
    ) -> Result<bool, sqlx::Error> {
        let allowed = chat_features::common::member_access::ActionCheck::allowed(
            &chat_features::mbr::mbr2002::sql_service::member_profile::SqliteActionCheck,
            connection,
            member,
            action,
        )
        .await?;
        self.ready.notify_one();
        Ok(allowed)
    }
}

#[tokio::test]
async fn rom2001_integration_023_revocation_before_write_lock_leaves_no_room() {
    let (pool, _, digest, path) = rom2001_file_fixture().await;
    let ready = std::sync::Arc::new(tokio::sync::Notify::new());
    let state = chat_features::rom::rom2001::sql_service::create::CreateRoomState::new(
        pool.clone(),
        chat_features::common::member_access::MemberChecks {
            actions: std::sync::Arc::new(NotifyingRoomAction {
                ready: ready.clone(),
            }),
            ..chat_features::config::composition::member_checks()
        },
    );
    let mut writer = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let preauthorized = ready.notified();
    let attempt = tokio::spawn(async move {
        state
            .create(digest, "撤權房間".into(), "default-category".into())
            .await
    });
    preauthorized.await;
    sqlx::query("UPDATE mbr_user_perm SET perm_filter='deny' WHERE user_id='rom-member' AND perm_id='member-room-create'")
        .execute(&mut *writer).await.unwrap();
    writer.commit().await.unwrap();
    assert!(matches!(
        attempt.await.unwrap(),
        Err(
            chat_features::rom::rom2001::api_service::implementation::MemberRoomError::Store(
                chat_features::rom::rom2001::sql_mapper::CreateRoomFailure::Forbidden
            )
        )
    ));
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    pool.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn rom2001_integration_024_unknown_category_keeps_escaped_draft_without_writes() {
    let (pool, app, cookie) = fixture().await;
    let form = format!(
        "name=%3Cdraft%3E&category=not-registered&csrf={}",
        csrf(&cookie, "create-room"),
    );
    let response = send(app, "/rom/rom2001/rat/create-room", Some(form), &cookie).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = to_bytes(response.into_body(), 128 * 1024).await.unwrap();
    let html = String::from_utf8(body.to_vec()).unwrap();
    assert!(html.contains("value=\"&lt;draft&gt;\""));
    assert!(html.contains("value=\"not-registered\""));
    assert!(html.contains("原分類無效，請重新選擇"));
    let category_select = html
        .split_once("id=\"room-category\"")
        .unwrap()
        .1
        .split_once("</select>")
        .unwrap()
        .0;
    assert!(category_select.contains("value=\"not-registered\""));
    let rooms: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rooms, 0);
}

#[tokio::test]
async fn rom2001_integration_025_ssr_requires_session_origin_and_csrf_without_writes() {
    let (pool, app, cookie) = fixture().await;
    let valid_csrf = csrf(&cookie, "create-room");
    let anonymous = send(
        app.clone(),
        "/rom/rom2001/rat/create-room",
        Some(format!("name=Anonymous&csrf={valid_csrf}")),
        "",
    )
    .await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    for (origin, token) in [
        ("http://evil.invalid", valid_csrf.as_str()),
        ("http://127.0.0.1:3000", "wrong"),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::post("/rom/rom2001/rat/create-room")
                    .header("cookie", &cookie)
                    .header("origin", origin)
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(format!("name=Denied&csrf={token}")))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rooms")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}
