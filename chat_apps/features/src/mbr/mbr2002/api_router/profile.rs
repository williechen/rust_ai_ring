//! 會員自助操作；身分與可操作範圍只能來自已驗證的會員工作階段。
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
use axum::response::Response;
use axum::routing::get;
use sqlx::SqlitePool;
use std::sync::Arc;

use crate::common::member_access::{AccessError, CREATE_ROOM_ACTION, PASSWORD_ACTION};
use crate::common::web::member_identity::MemberIdentity;
use crate::common::web::member_request::{csrf, db_error, reject_target_query, verify_csrf};
use crate::mbr::mbr2002::api_dto::ProfileUpdate;
use crate::mbr::mbr2002::api_service::profile::{self as profile_service, ProfileError};
use crate::mbr::mbr2002::sql_mapper::ProfileStore;

pub const PROFILE: &str = profile_service::ACTION;

#[derive(Clone)]
struct ProfileState {
    pool: SqlitePool,
    store: Arc<dyn ProfileStore>,
    identity: Arc<dyn MemberIdentity>,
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

pub async fn allowed(pool: &SqlitePool, user: &str, action: &str) -> Result<bool, StatusCode> {
    crate::mbr::mbr2002::sql_service::member_profile::is_allowed(pool, user, action)
        .await
        .map_err(db_error)
}

pub fn routes(
    pool: SqlitePool,
    store: Arc<dyn ProfileStore>,
    identity: Arc<dyn crate::common::web::member_identity::MemberIdentity>,
) -> Router {
    Router::new()
        .route("/profile", get(profile_page))
        .route("/rat/update-profile", axum::routing::post(profile))
        .route("/rat/read-capabilities", get(capabilities))
        .with_state(ProfileState {
            pool,
            store,
            identity,
        })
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
    let digest = state
        .identity
        .session_digest(&headers)
        .map_err(AccessError::http_status)?;
    let saved = profile_service::read(state.store.as_ref(), &digest)
        .await
        .map_err(profile_status)?;
    let html = crate::mbr::mbr2002::web_ui::implementation::render_profile_values(
        csrf(state.identity.as_ref(), &headers, "member-profile")?,
        saved.display_name,
        saved.email,
        String::new(),
    );
    // 授權完成後才延長同一 Session，拒絕的請求不能續期。
    let cookie = state
        .identity
        .renew_cookie(&headers)
        .await
        .map_err(AccessError::http_status)?;
    Ok((
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::SET_COOKIE, cookie.as_str()),
        ],
        Html(html),
    )
        .into_response())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    display_name: String,
    email: String,
    csrf: String,
}

fn profile_feedback(
    identity: &dyn MemberIdentity,
    status: StatusCode,
    headers: &HeaderMap,
    form: &Profile,
    message: &str,
) -> Result<Response, StatusCode> {
    let html = crate::mbr::mbr2002::web_ui::implementation::render_profile_values(
        csrf(identity, headers, "member-profile")?,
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
    let digest = state
        .identity
        .session_digest(&headers)
        .map_err(AccessError::http_status)?;
    profile_service::read(state.store.as_ref(), &digest)
        .await
        .map_err(profile_status)?;
    verify_csrf(
        state.identity.as_ref(),
        &headers,
        "member-profile",
        &form.csrf,
    )?;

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
                state.identity.as_ref(),
                StatusCode::UNPROCESSABLE_ENTITY,
                &headers,
                &form,
                "請檢查顯示名稱與 Email 格式",
            );
        }
        Err(ProfileError::Conflict) => {
            return profile_feedback(
                state.identity.as_ref(),
                StatusCode::CONFLICT,
                &headers,
                &form,
                "這個 Email 已被使用，請換一個後再儲存",
            );
        }
        Err(ProfileError::Unavailable) => {
            return profile_feedback(
                state.identity.as_ref(),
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
                csrf(state.identity.as_ref(), &headers, "member-profile")?,
                saved.display_name,
                saved.email,
                "本人資料已儲存".to_owned(),
            ),
        ),
    )
        .into_response())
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
    State(state): State<ProfileState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let pool = state.pool.clone();
    let identity = state.identity.as_ref();
    let user = identity
        .active_member(&headers)
        .await
        .map_err(AccessError::http_status)?;
    let restricted = initial(&pool, &user).await?;
    Ok((
        [(header::CACHE_CONTROL, "no-store")],
        Json(Capabilities {
            create_room: !restricted && allowed(&pool, &user, CREATE_ROOM_ACTION).await?,
            update_profile: !restricted && allowed(&pool, &user, PROFILE).await?,
            update_password: allowed(&pool, &user, PASSWORD_ACTION).await?,
            create_csrf: csrf(identity, &headers, "create-room")?,
            logout_csrf: csrf(identity, &headers, "logout")?,
        }),
    ))
}
