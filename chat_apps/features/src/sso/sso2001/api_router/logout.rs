use axum::Form;
use axum::Router;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::post;
use serde::Deserialize;
use shared::auth::token_digest;
use sqlx::SqlitePool;

#[derive(Deserialize)]
pub struct LogoutForm {
    pub csrf: String,
}

pub fn routes(pool: SqlitePool) -> Router {
    Router::new()
        .route("/rat/delete-session", post(logout))
        .with_state(pool)
}

pub async fn logout(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
    Form(form): Form<LogoutForm>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some("http://127.0.0.1:3000") {
        return Err(StatusCode::FORBIDDEN);
    }

    let token = crate::sso::sso2001::api_router::session::session_cookie(&headers)?;

    if form.csrf != token_digest(&format!("logout:{token}")) {
        return Err(StatusCode::FORBIDDEN);
    }

    let revoked =
        crate::sso::sso2001::sql_service::member_session::revoke(&pool, &token_digest(&token))
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !revoked {
        return Err(StatusCode::UNAUTHORIZED);
    }

    Ok((
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, "/rdi/rdi2001/index"),
            (
                header::SET_COOKIE,
                "chat_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
    )
        .into_response())
}
