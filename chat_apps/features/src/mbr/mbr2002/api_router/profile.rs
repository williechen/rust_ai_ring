//! 會員自助操作；身分與可操作範圍只能來自已驗證的會員工作階段。
use argon2::Argon2;
use argon2::PasswordHash;
use argon2::PasswordHasher;
use argon2::PasswordVerifier;
use axum::Form;
use axum::Json;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;
use axum::routing::get;
use shared::auth::token_digest;
use sqlx::SqlitePool;
use std::sync::Arc;

use crate::mbr::mbr2002::api_dto::ProfileUpdate;
use crate::mbr::mbr2002::api_service::profile::{self as profile_service, ProfileError};
use crate::mbr::mbr2002::sql_mapper::ProfileStore;
pub const ROOM: &str = "member-room-create";
pub const PROFILE: &str = profile_service::ACTION;
pub const PASSWORD: &str = "member-password-update";

#[derive(Clone)]
struct ProfileState {
    pool: SqlitePool,
    store: Arc<dyn ProfileStore>,
}

fn profile_status(error: ProfileError) -> StatusCode {
    match error {
        ProfileError::Unauthorized => StatusCode::UNAUTHORIZED,
        ProfileError::Forbidden => StatusCode::FORBIDDEN,
        ProfileError::InvalidInput => StatusCode::UNPROCESSABLE_ENTITY,
        ProfileError::Conflict => StatusCode::CONFLICT,
        ProfileError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

fn db_error(e: sqlx::Error) -> StatusCode {
    match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => StatusCode::CONFLICT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}

fn raw(headers: &HeaderMap) -> Result<String, StatusCode> {
    crate::sso::sso2001::api_router::session::session_cookie(headers)
}

fn csrf(headers: &HeaderMap, operation: &str) -> Result<String, StatusCode> {
    Ok(token_digest(&format!("{operation}:{}", raw(headers)?)))
}

fn verify_csrf(headers: &HeaderMap, operation: &str, value: &str) -> Result<(), StatusCode> {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some("http://127.0.0.1:3000")
        || csrf(headers, operation)? != value
    {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}

pub async fn allowed(pool: &SqlitePool, user: &str, action: &str) -> Result<bool, StatusCode> {
    crate::mbr::mbr2002::sql_service::member_profile::is_allowed(pool, user, action)
        .await
        .map_err(db_error)
}

pub async fn require_action(
    pool: &SqlitePool,
    headers: &HeaderMap,
    action: &str,
) -> Result<String, StatusCode> {
    let user = crate::sso::sso2001::api_router::session::active_member(pool, headers).await?;
    if !allowed(pool, &user, action).await? {
        return Err(StatusCode::FORBIDDEN);
    }
    let initial: bool = sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
        .bind(&user)
        .fetch_one(pool)
        .await
        .map_err(db_error)?;
    if initial && action != PASSWORD {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(user)
}

// 資料變更與身分、操作權限重驗放在同一個 SQLite 交易。
async fn transaction_user(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    headers: &HeaderMap,
    action: &str,
) -> Result<(String, String), StatusCode> {
    let row:Option<(String,String,bool)>=sqlx::query_as("SELECT u.id,u.user_pd,u.is_init_pd FROM mbr_user u JOIN mbr_session s ON s.mbr_user_id=u.id WHERE s.token_hash=?1 AND s.expires_at>unixepoch() AND u.user_status='active'").bind(token_digest(&raw(headers)?)).fetch_optional(&mut **tx).await.map_err(db_error)?;
    let (id, hash, initial) = row.ok_or(StatusCode::UNAUTHORIZED)?;
    let permit =
        crate::mbr::mbr2002::sql_service::member_profile::is_allowed(&mut **tx, &id, action)
            .await
            .map_err(db_error)?;
    if !permit || (initial && action != PASSWORD) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok((id, hash))
}

pub fn routes(pool: SqlitePool, store: Arc<dyn ProfileStore>) -> Router {
    let profile = Router::new()
        .route("/profile", get(profile_page))
        .route("/rat/update-profile", axum::routing::post(profile))
        .with_state(ProfileState {
            pool: pool.clone(),
            store,
        });
    Router::new()
        .route("/rat/read-capabilities", get(capabilities))
        .with_state(pool)
        .merge(profile)
        .route_layer(axum::middleware::from_fn(reject_target_query))
        .layer(DefaultBodyLimit::max(4096))
}

/// SSO2002 的密碼操作沿用會員工作階段，路由尾段由功能碼 Router 管理。
pub fn password_routes(pool: SqlitePool) -> Router {
    Router::new()
        .route("/index", get(password_page))
        .route("/rat/update-password", axum::routing::post(password))
        .with_state(pool)
        .route_layer(axum::middleware::from_fn(reject_target_query))
        .layer(DefaultBodyLimit::max(4096))
}

async fn profile_page(
    State(state): State<ProfileState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let digest = token_digest(&raw(&headers)?);
    let saved = profile_service::read(state.store.as_ref(), &digest)
        .await
        .map_err(profile_status)?;
    let html = crate::mbr::mbr2002::web_ui::implementation::render_profile_values(
        csrf(&headers, "member-profile")?,
        saved.display_name,
        saved.email,
        String::new(),
    );
    // 授權完成後才延長同一 Session，拒絕的請求不能續期。
    let cookie =
        crate::sso::sso2001::api_router::session::renew_member_cookie(&state.pool, &headers)
            .await?;
    Ok((
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::SET_COOKIE, cookie.as_str()),
        ],
        Html(html),
    )
        .into_response())
}

async fn password_page(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let user = require_action(&pool, &headers, PASSWORD).await?;
    let initial: bool = sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
        .bind(user)
        .fetch_one(&pool)
        .await
        .map_err(db_error)?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Html(crate::mbr::mbr2002::web_ui::pages::render_password(
            csrf(&headers, "member-password")?,
            initial,
        )),
    ))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    display_name: String,
    email: String,
    csrf: String,
}

fn profile_feedback(
    status: StatusCode,
    headers: &HeaderMap,
    form: &Profile,
    message: &str,
) -> Result<Response, StatusCode> {
    let html = crate::mbr::mbr2002::web_ui::implementation::render_profile_values(
        csrf(headers, "member-profile")?,
        form.display_name.clone(),
        form.email.clone(),
        message.to_owned(),
    );
    Ok((status, [(header::CACHE_CONTROL, "no-store")], Html(html)).into_response())
}

async fn profile(
    State(state): State<ProfileState>,
    headers: HeaderMap,
    Form(form): Form<Profile>,
) -> Result<Response, StatusCode> {
    let digest = token_digest(&raw(&headers)?);
    profile_service::read(state.store.as_ref(), &digest)
        .await
        .map_err(profile_status)?;
    verify_csrf(&headers, "member-profile", &form.csrf)?;

    let saved = match profile_service::update(
        state.store.as_ref(),
        &digest,
        ProfileUpdate {
            display_name: form.display_name.clone(),
            email: form.email.clone(),
        },
    )
    .await
    {
        Ok(saved) => saved,
        Err(ProfileError::InvalidInput) => {
            return profile_feedback(
                StatusCode::UNPROCESSABLE_ENTITY,
                &headers,
                &form,
                "請檢查顯示名稱與 Email 格式",
            );
        }
        Err(ProfileError::Conflict) => {
            return profile_feedback(
                StatusCode::CONFLICT,
                &headers,
                &form,
                "這個 Email 已被使用，請換一個後再儲存",
            );
        }
        Err(ProfileError::Unavailable) => {
            return profile_feedback(
                StatusCode::SERVICE_UNAVAILABLE,
                &headers,
                &form,
                "暫時無法儲存，輸入已保留，請稍後重試",
            );
        }
        Err(error) => return Err(profile_status(error)),
    };
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Html(
            crate::mbr::mbr2002::web_ui::implementation::render_profile_values(
                csrf(&headers, "member-profile")?,
                saved.display_name,
                saved.email,
                "本人資料已儲存".to_owned(),
            ),
        ),
    )
        .into_response())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Password {
    current_password: String,
    new_password: String,
    confirm_password: String,
    csrf: String,
}

async fn password(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
    Form(form): Form<Password>,
) -> Result<Response, StatusCode> {
    let user = require_action(&pool, &headers, PASSWORD).await?;
    verify_csrf(&headers, "member-password", &form.csrf)?;
    if form.current_password.is_empty()
        || form.current_password.len() > 128
        || !(8..=128).contains(&form.new_password.len())
        || form.new_password != form.confirm_password
        || form.new_password == form.current_password
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let current: String = sqlx::query_scalar("SELECT user_pd FROM mbr_user WHERE id=?1")
        .bind(user)
        .fetch_one(&pool)
        .await
        .map_err(db_error)?;
    let checked = current.clone();
    let encoded = tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&checked).map_err(|_| StatusCode::UNAUTHORIZED)?;
        Argon2::default()
            .verify_password(form.current_password.as_bytes(), &parsed)
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
        Argon2::default()
            .hash_password(form.new_password.as_bytes())
            .map(|h| h.to_string())
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
    })
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)??;
    let mut tx = pool.begin().await.map_err(db_error)?;
    let (id, hash) = transaction_user(&mut tx, &headers, PASSWORD).await?;
    if hash != current {
        return Err(StatusCode::UNAUTHORIZED);
    }
    sqlx::query(
        "UPDATE mbr_user SET user_pd=?1,is_init_pd=FALSE,updated_at=CURRENT_TIMESTAMP WHERE id=?2",
    )
    .bind(encoded)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    sqlx::query("DELETE FROM mbr_session WHERE mbr_user_id=?1")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
    sqlx::query("DELETE FROM mbr_login_attempt WHERE user_id=?1")
        .bind(&id)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
    tx.commit().await.map_err(db_error)?;
    Ok((
        [
            (
                header::SET_COOKIE,
                "chat_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Redirect::to("/sso/sso2001/index"),
    )
        .into_response())
}

pub async fn account_markup(
    pool: &SqlitePool,
    headers: &HeaderMap,
    mut html: String,
) -> Result<String, StatusCode> {
    let user = crate::sso::sso2001::api_router::session::active_member(pool, headers).await?;
    let initial: bool = sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
        .bind(&user)
        .fetch_one(pool)
        .await
        .map_err(db_error)?;
    if !allowed(pool, &user, ROOM).await? || initial {
        if let Some(start) =
            html.find("<form method=\"post\" action=\"/rom/rom2001/rat/create-room\"")
        {
            if let Some(end) = html[start..].find("</form>") {
                html.replace_range(start..start + end + 7, "");
            }
        }
    }
    let mut links = String::new();
    if !initial {
        links.push_str("<a href=\"/rom/rom2001/owned-rooms\">我管理的房間</a>");
    }
    for (action, path, label) in [
        (PROFILE, "/mbr/mbr2002/profile", "修改本人資料"),
        (PASSWORD, "/sso/sso2002/index", "修改本人密碼"),
    ] {
        if allowed(pool, &user, action).await? && (!initial || action == PASSWORD) {
            links.push_str(&format!("<a href=\"{path}\">{label}</a>"));
        }
    }
    Ok(html.replacen("</main>", &format!("{links}</main>"), 1))
}

pub async fn initial(pool: &SqlitePool, user: &str) -> Result<bool, StatusCode> {
    crate::mbr::mbr2002::sql_service::member_profile::requires_password_change(pool, user)
        .await
        .map_err(db_error)
}

#[derive(serde::Serialize)]
struct Capabilities {
    create_room: bool,
    update_profile: bool,
    update_password: bool,
    create_csrf: String,
    logout_csrf: String,
}

async fn capabilities(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let user = crate::sso::sso2001::api_router::session::active_member(&pool, &headers).await?;
    let restricted = initial(&pool, &user).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(Capabilities {
            create_room: !restricted && allowed(&pool, &user, ROOM).await?,
            update_profile: !restricted && allowed(&pool, &user, PROFILE).await?,
            update_password: allowed(&pool, &user, PASSWORD).await?,
            create_csrf: csrf(&headers, "create-room")?,
            logout_csrf: csrf(&headers, "logout")?,
        }),
    ))
}

async fn reject_target_query(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Result<Response, StatusCode> {
    if request.uri().query().is_some_and(|q| !q.is_empty()) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    Ok(next.run(request).await)
}
