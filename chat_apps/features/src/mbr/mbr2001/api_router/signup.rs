//! MBR2001 會員註冊的 HTTP 入口。
use argon2::Argon2;
use argon2::PasswordHasher;
use axum::Form;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;
use axum::routing::get;
use sqlx::SqlitePool;

#[derive(serde::Deserialize)]
struct Signup {
    username: String,
    email: String,
    display_name: String,
    password: String,
}

/// 會員路由的連線池與注入的 SSO2001 會員身分介面。
#[derive(Clone)]
struct MemberState {
    pool: SqlitePool,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
}

pub fn routes(
    pool: SqlitePool,
    identity: std::sync::Arc<dyn crate::common::web::member_identity::MemberIdentity>,
) -> Router {
    Router::new()
        .route("/index", get(page))
        .route("/rat/create-member", axum::routing::post(signup))
        .route("/complete", get(complete))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(MemberState { identity, pool })
}

async fn complete() -> impl IntoResponse {
    (
        [("cache-control", "no-store")],
        Html(crate::mbr::mbr2001::web_ui::render_signup(true)),
    )
}

async fn page() -> Html<String> {
    Html(crate::mbr::mbr2001::web_ui::render_signup(false))
}

async fn signup(
    State(MemberState { pool, identity }): State<MemberState>,
    headers: HeaderMap,
    Form(form): Form<Signup>,
) -> Result<Response, StatusCode> {
    // 檢查請求來源，僅允許來自 http://127.0.0.1:3000 的請求
    if headers.get("origin").and_then(|v| v.to_str().ok()) != Some("http://127.0.0.1:3000") {
        return Err(StatusCode::FORBIDDEN);
    }

    // 註冊允許沒有 Cookie；歧義的舊身分不能決定要撤銷哪一個 Session。
    let previous_session = identity
        .optional_session_digest(&headers)
        .map_err(crate::common::member_access::AccessError::http_status)?;
    let username = form.username.trim().to_owned();
    let email = form.email.trim().to_ascii_lowercase();
    let display = form.display_name.trim().to_owned();
    // 密碼至少為 8 個 UTF-8 位元組，伺服器必須重新驗證所有限制。
    // 電子郵件只做基本格式檢查，驗證信屬於獨立功能。
    let email_parts: Vec<_> = email.split('@').collect();
    if !(3..=32).contains(&username.len())
        || !username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || !(1..=32).contains(&display.chars().count())
        || !email.is_ascii()
        || email.len() > 254
        || email_parts.len() != 2
        || email_parts[0].is_empty()
        || !email_parts[1].contains('.')
        || email_parts[1].starts_with('.')
        || email_parts[1].ends_with('.')
        || email
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        || !(8..=128).contains(&form.password.len())
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    let password_hash = tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(form.password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|_| ())
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut tx = pool
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let member_id = uuid::Uuid::new_v4().to_string();
    let inserted = sqlx::query(
        r#"INSERT INTO mbr_user (id
            ,user_acnt
            ,user_pd
            ,user_email
            ,user_name
            ,user_status
            ,is_init_pd
            ,created_at
            ,updated_at
        ) VALUES (?1,?2,?3,?4,?5,'active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)"#,
    )
    .bind(&member_id)
    .bind(&username)
    .bind(password_hash)
    .bind(&email)
    .bind(&display)
    .execute(&mut *tx)
    .await;
    if let Err(error) = inserted {
        if !matches!(&error, sqlx::Error::Database(db) if db.is_unique_violation()) {
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
        tx.rollback()
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let html = crate::mbr::mbr2001::web_ui::render_signup_conflict(username, email, display);
        return Ok((
            StatusCode::CONFLICT,
            [("cache-control", "no-store")],
            Html(html),
        )
            .into_response());
    }

    sqlx::query("INSERT INTO mbr_user_role(user_id,role_id,created_at) VALUES(?1,'member-default',CURRENT_TIMESTAMP)")
        .bind(&member_id).execute(&mut *tx).await.map_err(|_|StatusCode::SERVICE_UNAVAILABLE)?;
    // 成功註冊不沿用目前瀏覽器的帳號或選房；資料與撤銷同交易提交。
    if let Some(digest) = previous_session {
        identity
            .revoke_in(&mut tx, &digest)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok((
        [
            (
                "set-cookie",
                "chat_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
            ),
            ("cache-control", "no-store"),
        ],
        Redirect::to("/mbr/mbr2001/complete"),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use crate::mbr::mbr2001::api_router::signup::*;
    use argon2::PasswordHash;
    use argon2::PasswordVerifier;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn signup_persists_and_rejects_duplicate() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261018073931_create_auth_user.sql"
        ))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261019221857_member_identity.sql"
        ))
        .execute(&pool)
        .await
        .unwrap();
        let app = Router::new().nest(
            "/mbr/mbr2001",
            routes(
                pool.clone(),
                crate::config::composition::member_identity(pool.clone()),
            ),
        );
        let body = "username=learner&email=learner%40example.test&display_name=Learner&password=lesson-only-password";
        for (input, expected) in [
            (body.to_owned(), StatusCode::SEE_OTHER),
            (body.replace("learner", "LEARNER"), StatusCode::CONFLICT),
            (
                body.replace("username=learner", "username=x"),
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::post("/mbr/mbr2001/rat/create-member")
                        .header("origin", "http://127.0.0.1:3000")
                        .header("content-type", "application/x-www-form-urlencoded")
                        .body(Body::from(input))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), expected);
            if expected == StatusCode::SEE_OTHER {
                assert_eq!(response.headers()["location"], "/mbr/mbr2001/complete");
            }
        }
        let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM mbr_user")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        let (hash,): (String,) = sqlx::query_as("SELECT user_pd FROM mbr_user")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(hash.starts_with("$argon2id$"));
        Argon2::default()
            .verify_password(b"lesson-only-password", &PasswordHash::new(&hash).unwrap())
            .unwrap();
        let response = app
            .oneshot(
                Request::post("/mbr/mbr2001/rat/create-member")
                    .header("origin", "http://evil.invalid")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}

#[cfg(test)]
mod correction_tests {
    use crate::mbr::mbr2001::api_router::signup::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn invalid_signup_is_rejected_before_db_write() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261018073931_create_auth_user.sql"
        ))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::raw_sql(include_str!(
            "../../../../migrations/20261019221857_member_identity.sql"
        ))
        .execute(&pool)
        .await
        .unwrap();
        let app = Router::new().nest(
            "/mbr/mbr2001",
            routes(
                pool.clone(),
                crate::config::composition::member_identity(pool.clone()),
            ),
        );
        let good =
            "username=learner&email=learner%40example.test&display_name=Learner&password=12345678";
        // 沒有既存帳號時仍須回傳 422，不能以電子郵件重複的 409 掩蓋驗證錯誤。
        for bad in [
            good.replace("username=learner", "username=x"),
            good.replace("username=learner", "username=bad-name"),
            good.replace("learner%40example.test", "not-an-email"),
            good.replace("display_name=Learner", "display_name=%20%20"),
            good.replace("password=12345678", "password=1234567"),
            good.replace("username=learner", &format!("username={}", "x".repeat(33))),
            good.replace(
                "display_name=Learner",
                &format!("display_name={}", "x".repeat(33)),
            ),
            good.replace(
                "password=12345678",
                &format!("password={}", "x".repeat(129)),
            ),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::post("/mbr/mbr2001/rat/create-member")
                        .header("origin", "http://127.0.0.1:3000")
                        .header("content-type", "application/x-www-form-urlencoded")
                        .body(Body::from(bad))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        }
        let (count,): (i64,) = sqlx::query_as("SELECT count(*) FROM mbr_user")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        // 下界與新版表單一致；保持 0.6 的自動隨機鹽 API。
        let response = app
            .oneshot(
                Request::post("/mbr/mbr2001/rat/create-member")
                    .header("origin", "http://127.0.0.1:3000")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(good))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
    }
}
