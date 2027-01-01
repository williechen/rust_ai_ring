use argon2::Argon2;
use argon2::PasswordHash;
use argon2::PasswordVerifier;
use axum::Form;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;
use axum::routing::get;
use serde::Deserialize;
use shared::auth::token_digest;
use sqlx::SqlitePool;

use crate::common::web::room_path::canonical_room_id;

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
    #[serde(default)]
    next: String,
}

pub fn routes(pool: SqlitePool) -> Router {
    Router::new()
        .route("/login", get(login_page))
        .route("/rat/create-session", axum::routing::post(login))
        .route("/rat/read-session", get(session_status))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(pool)
}

pub fn account_routes(pool: SqlitePool) -> Router {
    Router::new().route("/index", get(account)).with_state(pool)
}

#[cfg(test)]
fn test_routes(pool: SqlitePool) -> Router {
    Router::new()
        .nest("/sso/sso2001", routes(pool.clone()))
        .nest("/mbr/mbr2002", account_routes(pool))
}

/// 同步延長有效工作階段與瀏覽器 Cookie。
async fn session_status(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let cookie =
        crate::sso::sso2001::api_router::session::renew_member_cookie(&pool, &headers).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::SET_COOKIE, cookie.as_str()),
        ],
    )
        .into_response())
}

/// 只接受站內規範化房間路徑，拒絕外部網址、片段、查詢字串及非規範識別碼。
fn safe_room_return(next: &str) -> Option<&str> {
    canonical_room_id(next).map(|_| next)
}

#[derive(Default, Deserialize)]
struct LoginReturn {
    #[serde(default)]
    next: String,
}

async fn login_page(Query(input): Query<LoginReturn>) -> Redirect {
    let location = safe_room_return(&input.next)
        .map(|target| format!("/sso/sso2001/index?next={}", target.replace('/', "%2F")))
        .unwrap_or_else(|| "/sso/sso2001/index".into());
    Redirect::to(&location)
}

fn login_failure(username: &str, next: &str) -> Response {
    // 只保留可顯示帳號與站內房間；Leptos負責HTML escaping。
    let username = if username.len() <= 32 {
        username.to_owned()
    } else {
        String::new()
    };
    let next = safe_room_return(next).unwrap_or("").to_owned();
    (
        StatusCode::UNAUTHORIZED,
        [(header::CACHE_CONTROL, "no-store")],
        Html(crate::sso::sso2001::web_ui::signin::render_login_failure(
            username, next,
        )),
    )
        .into_response()
}

fn login_wait(username: &str, next: &str, seconds: String, invalid: bool) -> Response {
    let target = safe_room_return(next).unwrap_or("").to_owned();
    let status = if invalid {
        StatusCode::UNAUTHORIZED
    } else {
        StatusCode::TOO_MANY_REQUESTS
    };
    (
        status,
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::RETRY_AFTER, seconds.as_str()),
        ],
        Html(crate::sso::sso2001::web_ui::signin::render_login_wait(
            username.to_owned(),
            target,
            seconds.clone(),
            invalid,
        )),
    )
        .into_response()
}

async fn login(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
    Form(input): Form<Credentials>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some("http://127.0.0.1:3000") {
        return Err(StatusCode::FORBIDDEN);
    }

    let name = input.username.trim();
    let valid = crate::sso::sso2001::api_service::input::valid_credentials(name, &input.password);
    if name.is_empty() || name.len() > 32 {
        return Ok(login_failure(name, &input.next));
    }

    let Some(mut attempt) =
        crate::sso::sso2001::sql_service::login_attempt::LoginAttempt::begin(&pool, name)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    else {
        return Ok(login_failure(name, &input.next));
    };

    let now = attempt
        .now()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    let wait = crate::sso::sso2001::api_service::implementation::pending(&mut attempt, now)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if wait != "0" {
        attempt
            .commit()
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        return Ok(login_wait(name, &input.next, wait, false));
    }
    if !valid {
        let now = attempt
            .now()
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        let wait = crate::sso::sso2001::api_service::implementation::reject(&mut attempt, now)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        attempt
            .commit()
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        return Ok(login_wait(name, &input.next, wait, true));
    }
    let hash = attempt.password_hash.clone();
    let initial = attempt.initial;
    let password = input.password;
    let verified = tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&hash).map_err(|_| ())?;
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .map(|_| true)
            .map_err(|_| ())
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if verified.is_err() {
        let now = attempt
            .now()
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        let wait = crate::sso::sso2001::api_service::implementation::reject(&mut attempt, now)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        attempt
            .commit()
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        return Ok(login_wait(name, &input.next, wait, true));
    }
    crate::sso::sso2001::api_service::implementation::accepted(&mut attempt)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    // 兩個獨立 UUIDv4 組成不可預測的 session bearer；不直接入庫。
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let hashed = token_digest(&token);
    let id = uuid::Uuid::new_v4().to_string();
    attempt
        .session(&id, &hashed)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    let cookie = crate::sso::sso2001::api_router::session::member_cookie(&token);

    let destination = if initial {
        "/sso/sso2002/index"
    } else {
        safe_room_return(&input.next).unwrap_or("/mbr/mbr2002/index")
    };

    Ok((
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, destination),
            (header::SET_COOKIE, cookie.as_str()),
        ],
    )
        .into_response())
}

async fn account(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Html<String>, StatusCode> {
    let user = crate::sso::sso2001::api_router::session::active_member(&pool, &headers).await?;
    let initial: bool = sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
        .bind(user)
        .fetch_one(&pool)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if initial {
        return Err(StatusCode::FORBIDDEN);
    }
    let Html(html) = crate::rom::rom2001::web_service::account_html(
        &pool,
        crate::sso::sso2001::api_router::session::csrf_for_logout(&headers)?,
        crate::sso::sso2001::api_router::session::csrf_for_create_room(&headers)?,
        String::new(),
        String::new(),
        None,
        "default-category".into(),
    )
    .await?;
    Ok(Html(
        crate::mbr::mbr2002::api_router::profile::account_markup(&pool, &headers, html).await?,
    ))
}

#[cfg(test)]
mod tests {
    use crate::sso::sso2001::api_router::signin::*;
    use argon2::PasswordHasher;
    use axum::body::Body;
    use axum::http::Request;
    use axum::http::StatusCode;
    use tower::ServiceExt;

    #[tokio::test]
    async fn password_login_creates_persisted_session_and_guards_account() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();

        crate::common::database::migrate(&pool).await.unwrap();

        let encoded = argon2::Argon2::default()
            .hash_password(b"lesson-only-password")
            .unwrap()
            .to_string();

        sqlx::query(
            "INSERT INTO mbr_user (id,user_acnt,user_pd,user_email,user_name,user_status,user_sexy,user_birthday,is_init_pd,created_at,updated_at) VALUES ('member-1','learner',?1,'learner@example.test','Learner','active',NULL,NULL,FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)"
        ).bind(encoded).execute(&pool).await.unwrap();

        let app = test_routes(pool.clone());

        let denied = app
            .clone()
            .oneshot(
                Request::get("/mbr/mbr2002/index")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);

        let bad = app
            .clone()
            .oneshot(
                Request::post("/sso/sso2001/rat/create-session")
                    .header("origin", "http://127.0.0.1:3000")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from("username=learner&password=wrong-password"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);

        sqlx::query("UPDATE mbr_login_attempt SET blocked_until='0'")
            .execute(&pool)
            .await
            .unwrap();
        let ok = app
            .clone()
            .oneshot(
                Request::post("/sso/sso2001/rat/create-session")
                    .header("origin", "http://127.0.0.1:3000")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from("username=LEARNER&password=lesson-only-password"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::SEE_OTHER);
        assert_eq!(ok.headers()["location"], "/mbr/mbr2002/index");

        let cookie = ok.headers()[axum::http::header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();

        let allowed = app
            .clone()
            .oneshot(
                Request::get("/mbr/mbr2002/index")
                    .header(axum::http::header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);

        let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM mbr_session")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        // 未指定返回位置、密碼錯誤、Cookie 與持久化都須遵守相同登入契約。
        let id = uuid::Uuid::new_v4();
        let next = format!("%2Fmsg%2Fmsg2001%2Froom%2F{id}");
        let return_login = app
            .clone()
            .oneshot(
                Request::post("/sso/sso2001/rat/create-session")
                    .header("origin", "http://127.0.0.1:3000")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(format!(
                        "username=LEARNER&password=lesson-only-password&next={next}"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(return_login.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            return_login.headers()["location"],
            format!("/msg/msg2001/room/{id}")
        );
        let hostile = app.oneshot(Request::post("/sso/sso2001/rat/create-session")
            .header("origin", "http://127.0.0.1:3000")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from("username=LEARNER&password=lesson-only-password&next=https%3A%2F%2Fevil.invalid"))
            .unwrap()).await.unwrap();
        assert_eq!(hostile.headers()["location"], "/mbr/mbr2002/index");
    }
}

#[cfg(test)]
mod login_redirect_tests {
    use axum::body::Body;
    use axum::body::to_bytes;
    use axum::http::Request;
    use axum::http::StatusCode;
    use tower::ServiceExt;

    #[tokio::test]
    async fn legacy_login_get_redirects_without_rendering_another_form() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let response = crate::sso::sso2001::api_router::signin::test_routes(pool)
            .oneshot(
                Request::get("/sso/sso2001/login")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()["location"], "/sso/sso2001/index");
        let body = to_bytes(response.into_body(), 16384).await.unwrap();
        assert!(!std::str::from_utf8(&body).unwrap().contains("<form"));
    }
}

#[cfg(test)]
mod account_room_tests {
    use crate::sso::sso2001::api_router::signin::*;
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
        let csrf =
            crate::sso::sso2001::api_router::session::csrf_for_create_room(&headers).unwrap();
        let response = crate::rom::rom2001::api_router::create::account_create_room(
            State(crate::config::composition::room_create_http_state(
                pool.clone(),
            )),
            headers,
            Form(crate::rom::rom2001::api_router::create::AccountRoomForm {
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

#[cfg(test)]
mod session_entry_tests {
    use crate::sso::sso2001::api_router::signin::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn session_endpoint_checks_active_revoked_and_expired_sqlite_session() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::common::database::migrate(&pool).await.unwrap();
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at)
            VALUES('day40-member','day40','hash','day40@example.invalid','Day40','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
            .execute(&pool).await.unwrap();
        let raw = "a".repeat(64);
        sqlx::query(
            "INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at)
            VALUES('day40-session','day40-member',?1,unixepoch()+60)",
        )
        .bind(shared::auth::token_digest(&raw))
        .execute(&pool)
        .await
        .unwrap();
        let app = test_routes(pool.clone());
        let anonymous = app
            .clone()
            .oneshot(
                Request::get("/sso/sso2001/rat/read-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let live = app
            .clone()
            .oneshot(
                Request::get("/sso/sso2001/rat/read-session")
                    .header("cookie", format!("chat_session={raw}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(live.status(), StatusCode::NO_CONTENT);
        assert_eq!(live.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            live.headers()
                .get(header::SET_COOKIE)
                .and_then(|value| value.to_str().ok()),
            Some(
                format!("chat_session={raw}; HttpOnly; SameSite=Lax; Path=/; Max-Age=86400")
                    .as_str()
            )
        );
        let remaining: i64 = sqlx::query_scalar(
            "SELECT expires_at-unixepoch() FROM mbr_session WHERE id='day40-session'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!((86_390..=86_400).contains(&remaining));
        sqlx::query("UPDATE mbr_user SET user_status='disabled' WHERE id='day40-member'")
            .execute(&pool)
            .await
            .unwrap();
        let disabled = app
            .clone()
            .oneshot(
                Request::get("/sso/sso2001/rat/read-session")
                    .header("cookie", format!("chat_session={raw}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(disabled.status(), StatusCode::UNAUTHORIZED);
        assert!(!disabled.headers().contains_key(header::SET_COOKIE));
        sqlx::query("UPDATE mbr_user SET user_status='active' WHERE id='day40-member'")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE mbr_session SET expires_at=unixepoch()-1 WHERE id='day40-session'")
            .execute(&pool)
            .await
            .unwrap();
        let expired = app
            .oneshot(
                Request::get("/sso/sso2001/rat/read-session")
                    .header("cookie", format!("chat_session={raw}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);
        assert!(!expired.headers().contains_key(header::SET_COOKIE));
        let still_expired: bool = sqlx::query_scalar(
            "SELECT expires_at<=unixepoch() FROM mbr_session WHERE id='day40-session'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(still_expired);
    }
}

#[cfg(test)]
mod login_return_tests {
    use axum::body::Body;
    use axum::http::Request;
    use axum::http::StatusCode;
    use tower::ServiceExt;
    #[tokio::test]
    async fn legacy_entry_preserves_only_canonical_room_return() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .unwrap();
        let app = crate::sso::sso2001::api_router::signin::test_routes(pool);
        let id = "11111111-1111-4111-8111-111111111111";
        for (query, expected) in [
            (
                format!("next=%2Fmsg%2Fmsg2001%2Froom%2F{id}"),
                format!("/sso/sso2001/index?next=%2Fmsg%2Fmsg2001%2Froom%2F{id}"),
            ),
            (
                "next=https%3A%2F%2Fevil.invalid".into(),
                "/sso/sso2001/index".into(),
            ),
            (
                "next=%2F%2Fevil.invalid".into(),
                "/sso/sso2001/index".into(),
            ),
            (
                format!("next=%2Fmsg%2Fmsg2001%2Froom%2F{id}%3Fadmin%3D1"),
                "/sso/sso2001/index".into(),
            ),
            (
                format!("next=%2Fmsg%2Fmsg2001%2Froom%2F{id}%23fragment"),
                "/sso/sso2001/index".into(),
            ),
            (
                "next=%2Fmsg%2Fmsg2001%2Froom%2Fnot-a-uuid".into(),
                "/sso/sso2001/index".into(),
            ),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::get(format!("/sso/sso2001/login?{query}"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::SEE_OTHER);
            assert_eq!(response.headers()["location"], expected);
        }
    }
}
