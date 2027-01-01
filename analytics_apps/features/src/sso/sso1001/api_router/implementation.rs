use crate::common::access::renewed;
use crate::config::authentication::auth::ORIGIN;
use crate::config::state::AppState;
use crate::sso::sso1001::api_dto::implementation::Login;
use crate::sso::sso1001::api_dto::implementation::LoginReturn;
use crate::sso::sso1001::sql_service::attempt::LoginAttempt;
use shared::auth::token_digest as digest;
use shared::login_wait::LOGIN_ROUNDS;

use argon2::Argon2;
use argon2::PasswordHash;
use argon2::PasswordVerifier;
use axum::Form;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;

pub(crate) async fn login_page(Query(input): Query<LoginReturn>) -> Html<String> {
    Html(
        crate::sso::sso1001::web_ui::implementation::render_login_with_next(
            "",
            "",
            crate::common::application::return_target::checked(&input.next).unwrap_or(""),
        ),
    )
}

fn login_feedback(status: StatusCode, name: &str, wait: &str, next: &str) -> Response {
    let message = if wait == "0" {
        "帳號或密碼錯誤".to_owned()
    } else {
        format!("請等待 {wait} 秒後重試")
    };
    let mut res = (
        status,
        Html(
            crate::sso::sso1001::web_ui::implementation::render_login_with_next(
                name, &message, next,
            ),
        ),
    )
        .into_response();
    if wait != "0"
        && let Ok(value) = wait.parse()
    {
        res.headers_mut().insert(header::RETRY_AFTER, value);
    }
    res
}

pub(crate) async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<Login>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }

    let return_to = crate::common::application::return_target::checked(&form.next)
        .unwrap_or("/rpt/rpt1001/index")
        .to_owned();
    let username = form.username.trim().to_owned();
    if !crate::sso::sso1001::api_service::input::valid(&form.username, "admin") {
        return Ok(login_feedback(
            StatusCode::UNAUTHORIZED,
            "",
            "0",
            &return_to,
        ));
    }

    let valid = crate::sso::sso1001::api_service::input::valid(&form.username, &form.password);
    for _ in 0..LOGIN_ROUNDS {
        if let Some(response) =
            try_login(&state, &username, &form.password, valid, &return_to).await?
        {
            return Ok(response);
        }
    }
    Err(StatusCode::SERVICE_UNAVAILABLE)
}

/// 讀取一次狀態並驗證密碼；其他登入已先更新狀態時回傳 `None`，由呼叫端重讀。
async fn try_login(
    state: &AppState,
    username: &str,
    password: &str,
    valid: bool,
    return_to: &str,
) -> Result<Option<Response>, StatusCode> {
    let unavailable = |_| StatusCode::SERVICE_UNAVAILABLE;
    let Some(attempt) = LoginAttempt::read(&state.pool, username)
        .await
        .map_err(unavailable)?
    else {
        return Ok(Some(login_feedback(
            StatusCode::UNAUTHORIZED,
            username,
            "0",
            return_to,
        )));
    };
    let wait = attempt.wait().await.map_err(unavailable)?;
    if wait != "0" {
        return Ok(Some(login_feedback(
            StatusCode::TOO_MANY_REQUESTS,
            username,
            &wait,
            return_to,
        )));
    }

    let (encoded, password) = (attempt.password_hash.clone(), password.to_owned());
    let verified = valid
        && tokio::task::spawn_blocking(move || {
            PasswordHash::new(&encoded).is_ok_and(|parsed| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .is_ok()
            })
        })
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !verified {
        let wait = attempt.reject().await.map_err(unavailable)?;
        return Ok(
            wait.map(|wait| login_feedback(StatusCode::UNAUTHORIZED, username, &wait, return_to))
        );
    }

    let raw = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let seconds = attempt
        .accept(&digest(&raw), &digest(&attempt.password_hash))
        .await
        .map_err(unavailable)?;
    let target = if attempt.initial {
        "/sso/sso1002/index"
    } else {
        return_to
    };
    Ok(seconds.map(|seconds| renewed(state, Redirect::to(target), &raw, seconds)))
}
