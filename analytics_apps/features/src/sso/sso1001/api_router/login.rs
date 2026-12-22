use crate::evi::evi1001::api_router::ingestion::IngestState;
use crate::evi::evi1001::sql_service::storage::summary_for_source;
use crate::evi::evi1001::sql_service::storage::summary_for_source_and_type;
use crate::sso::sso1001::api_router::cookie::raw_cookie;
use crate::sso::sso1001::api_service::implementation as attempts;

use argon2::Argon2;
use argon2::PasswordHash;
use argon2::PasswordHasher;
use argon2::PasswordVerifier;
use axum::Form;
use axum::Json;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::Request;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::middleware::Next;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;
use axum::routing::get;
use axum::routing::post;
use serde::Deserialize;
use sha2::Digest;
use sha2::Sha256;

use crate::config::authentication::auth::ORIGIN;
use crate::sso::sso1001::api_router::implementation::login;
use crate::sso::sso1001::api_router::implementation::login_page;

pub(crate) fn digest(value: &str) -> String {
    Sha256::digest(value.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn cookie(raw: &str, seconds: i64) -> String {
    format!("analytics_session={raw}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}")
}

pub(crate) fn renewed(response: impl IntoResponse, raw: &str, seconds: i64) -> Response {
    let mut response = response.into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        cookie(raw, seconds).parse().expect("validated hex token"),
    );
    response
}

// 每次受保護請求都重新核對帳號狀態、強制改密碼狀態及密碼指紋。
pub(crate) async fn session(
    state: &IngestState,
    headers: &HeaderMap,
) -> Result<(bool, String, i64), StatusCode> {
    let raw = raw_cookie(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let found = crate::sso::sso1001::sql_service::session::lookup(&state.pool, &digest(&raw))
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let (restricted, must_change, current, fingerprint, _id) =
        found.ok_or(StatusCode::UNAUTHORIZED)?;
    if digest(&current) != fingerprint {
        return Err(StatusCode::UNAUTHORIZED);
    }
    // 此處只驗證身分；權限、CSRF 與表單檢查仍可能拒絕請求。
    let seconds = crate::sso::sso1001::sql_service::settings::read(&state.pool)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((restricted || must_change, raw, seconds))
}

/// 僅在處理器回傳已授權結果後提交續期。
/// 處理器以相同 Session Cookie 表示續期；登入與登出的 Cookie 值不同，
/// 由各自的交易處理，不在這裡重複續期。
async fn renew_authorized_session(
    State(state): State<IngestState>,
    request: Request,
    next: Next,
) -> Response {
    let raw = raw_cookie(request.headers());
    let mut response = next.run(request).await;
    let Some(raw) = raw else { return response };
    let prefix = format!("analytics_session={raw};");
    let intends_renewal = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|value| value.to_str().is_ok_and(|value| value.starts_with(&prefix)));
    let catalog_read = response
        .extensions_mut()
        .remove::<crate::acl::acl1001::api_router::catalog::CatalogReadSucceeded>()
        .is_some();
    if !intends_renewal && !catalog_read {
        return response;
    }
    if response.status().is_client_error() || response.status().is_server_error() {
        let keep: Vec<_> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter(|value| !value.to_str().is_ok_and(|value| value.starts_with(&prefix)))
            .cloned()
            .collect();
        response.headers_mut().remove(header::SET_COOKIE);
        for value in keep {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
        return response;
    }
    use crate::sso::sso1001::api_service::implementation::RenewalError;
    use crate::sso::sso1001::api_service::implementation::renew;
    let renewed_seconds = renew(
        &crate::sso::sso1001::sql_service::session::PgSessionRenewal(&state.pool),
        &digest(&raw),
    )
    .await
    .map_err(|error| match error {
        RenewalError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        RenewalError::Unauthorized => StatusCode::UNAUTHORIZED,
    });
    match renewed_seconds {
        Ok(seconds) => renewed(response, &raw, seconds),
        Err(status) => status.into_response(),
    }
}

/// 每次業務查詢都必須具有有效的人員工作階段與對應來源授權。
pub(crate) async fn require_source_session(
    state: &IngestState,
    headers: &HeaderMap,
    source: &str,
) -> Result<(String, i64), StatusCode> {
    let (restricted, raw, seconds) = session(state, headers).await?;
    if restricted {
        return Err(StatusCode::FORBIDDEN);
    }

    if !matches!(source, "web_chat" | "desktop_pet") {
        return Err(StatusCode::BAD_REQUEST);
    }

    let path = match source {
        "web_chat" => "/api/v1/events/web_chat",
        "desktop_pet" => "/api/v1/events/desktop_pet",
        _ => unreachable!(),
    };

    let allowed = crate::acl::acl1001::api_router::acl::allowed(
        state,
        &raw,
        path,
        crate::acl::acl1001::api_router::acl::Crud::Read,
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;

    if !allowed {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok((raw, seconds))
}

async fn change_page(
    State(state): State<IngestState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (restricted, raw, seconds) = session(&state, &headers).await?;
    let csrf = digest(&format!("change-password:{raw}"));
    let can_update = crate::acl::acl1001::api_router::acl::allowed(
        &state,
        &raw,
        "/change-password",
        crate::acl::acl1001::api_router::acl::Crud::Update,
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let pages = crate::acl::acl1001::api_router::acl::pages(&state, &raw).await?;
    let html = crate::rpt::rpt1001::web_ui::dashboard::render_change_password_authorized(
        restricted,
        csrf,
        digest(&format!("logout:{raw}")),
        pages,
        can_update,
    );
    Ok(renewed(Html(html), &raw, seconds))
}

#[derive(Deserialize)]
struct PasswordChange {
    current_password: String,
    new_password: String,
    confirm_password: String,
    email: String,
    csrf: String,
}

async fn change_password(
    State(state): State<IngestState>,
    headers: HeaderMap,
    Form(form): Form<PasswordChange>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }
    let (_, raw, _seconds) = session(&state, &headers).await?;
    if form.csrf != digest(&format!("change-password:{raw}")) {
        return Err(StatusCode::FORBIDDEN);
    }
    let email = form.email.trim().to_ascii_lowercase();
    let pieces: Vec<_> = email.split('@').collect();
    if !(8..=128).contains(&form.new_password.len())
        || form.current_password.is_empty()
        || form.current_password.len() > 128
        || form.new_password != form.confirm_password
        || form.new_password == form.current_password
        || email.len() > 254
        || !email.is_ascii()
        || email
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        || pieces.len() != 2
        || pieces[0].is_empty()
        || !pieces[1].contains('.')
        || pieces[1].starts_with('.')
        || pieces[1].ends_with('.')
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // 重驗本次有效 Session，鎖定會員與 Session，不能靠前端或先前 GET 的結果授權。
    let row: Option<(String, String, String)> = sqlx::query_as(
        r#"SELECT u.id
            ,u.user_pd
            ,s.credential_fingerprint
        FROM uac_user u
        JOIN uac_login_session s
            ON s.user_id=u.id
        WHERE s.token_hash=$1
            AND s.expires_at>floor(extract(epoch from now()))::bigint
            AND u.user_status='active' 
        FOR UPDATE OF u,s"#,
    )
    .bind(digest(&raw))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let (id, current, fingerprint) = row.ok_or(StatusCode::UNAUTHORIZED)?;
    if digest(&current) != fingerprint {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let permit: bool =
        sqlx::query_scalar(crate::acl::acl1001::sql_service::permissions::PERMISSION_SQL)
            .bind(digest(&raw))
            .bind("/change-password")
            .bind("update")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !permit {
        return Err(StatusCode::FORBIDDEN);
    }

    let encoded = tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&current).map_err(|_| StatusCode::UNAUTHORIZED)?;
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
    sqlx::query(
        r#"UPDATE uac_user
            SET user_pd=$1
                ,user_email=$2
                ,is_init_pd=FALSE
                ,updated_at=now()
        WHERE id=$3"#,
    )
    .bind(encoded)
    .bind(email)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref d) if d.is_unique_violation() => StatusCode::CONFLICT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    })?;
    crate::sso::sso1001::sql_service::session::revoke_after_password_change(&mut tx, &id)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    crate::usr::usr1001::sql_service::audit::record_own_password_change(&mut tx, &id)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, "/login"),
            (
                header::SET_COOKIE,
                "analytics_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
            ),
        ],
    )
        .into_response())
}

#[derive(Default, Deserialize)]
struct DashboardSourceQuery {
    range: Option<String>,
    source: Option<String>,
    event_type: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
    start: Option<String>,
    end: Option<String>,
}

async fn dashboard(
    State(state): State<IngestState>,
    headers: HeaderMap,
    Query(query): Query<DashboardSourceQuery>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> Response {
    let (restricted, raw, seconds) = match session(&state, &headers).await {
        Ok(v) => v,
        Err(StatusCode::UNAUTHORIZED) => {
            return Redirect::to(&crate::common::application::return_target::login_location(
                &uri.to_string(),
            ))
            .into_response();
        }
        Err(e) => return e.into_response(),
    };
    if restricted {
        return renewed(Redirect::to("/change-password"), &raw, seconds);
    }

    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(10);

    let default_source = if query.source.is_none() {
        match require_source_session(&state, &headers, "web_chat").await {
            Ok(_) => "web_chat",
            Err(StatusCode::FORBIDDEN) => "desktop_pet",
            Err(status) => return status.into_response(),
        }
    } else {
        "web_chat"
    };

    let source = query.source.as_deref().unwrap_or(default_source);

    let Some(source_label) = crate::rpt::rpt1001::api_router::source::source_label(source) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    if let Err(status) = require_source_session(&state, &headers, source).await {
        if status == StatusCode::FORBIDDEN {
            return (
                status,
                axum::response::Html(
                    crate::rpt::rpt1001::web_ui::dashboard::render_source_forbidden(),
                ),
            )
                .into_response();
        }
        return status.into_response();
    }

    if page == 0 || ![10, 25, 50].contains(&page_size) {
        return (
            StatusCode::BAD_REQUEST,
            Html(
                crate::rpt::rpt1001::web_ui::dashboard::render_invalid_pagination(
                    source.to_owned(),
                    query.event_type.clone().unwrap_or_default(),
                    page.max(1),
                    if [10, 25, 50].contains(&page_size) {
                        page_size
                    } else {
                        10
                    },
                    query.start.clone().unwrap_or_default(),
                    query.end.clone().unwrap_or_default(),
                ),
            ),
        )
            .into_response();
    }

    let recent_week = query.range.as_deref() == Some("week");
    let kind = query.event_type.as_deref().unwrap_or("").trim();
    if !kind.is_empty()
        && (!crate::evi::evi1001::api_service::input::valid_event_type(kind) || kind.contains('\0'))
    {
        return (
            StatusCode::BAD_REQUEST,
            Html(
                crate::rpt::rpt1001::web_ui::text_query::render_invalid_text(
                    source.to_owned(),
                    query.event_type.clone().unwrap_or_default(),
                    page_size,
                    query.start.clone().unwrap_or_default(),
                    query.end.clone().unwrap_or_default(),
                    recent_week,
                ),
            ),
        )
            .into_response();
    }

    let unavailable = || {
        let mut retry = format!(
            "/dashboard?source={source}&event_type={}",
            crate::rpt::rpt1001::web_service::encode_query_component(kind)
        );
        if let Some(range) = query.range.as_deref() {
            retry.push_str(&format!(
                "&range={}",
                crate::rpt::rpt1001::web_service::encode_query_component(range)
            ));
        }
        if query.page.is_some() || query.page_size.is_some() {
            retry.push_str(&format!("&page={page}&page_size={page_size}"));
        }
        for (name, value) in [
            ("start", query.start.as_deref()),
            ("end", query.end.as_deref()),
        ] {
            if let Some(value) = value {
                retry.push_str(&format!(
                    "&{name}={}",
                    crate::rpt::rpt1001::web_service::encode_query_component(value)
                ));
            }
        }
        renewed(
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Html(crate::rpt::rpt1001::web_ui::dashboard::render_dashboard_unavailable(retry)),
            ),
            &raw,
            seconds,
        )
    };

    use crate::rpt::rpt1001::api_service::daily::{DashboardDailyError, load_dashboard};
    use crate::rpt::rpt1001::sql_service::daily::{DailyError, PgDailyReport};

    let daily = match load_dashboard(
        &PgDailyReport(state.pool.clone()),
        source,
        kind,
        recent_week,
        query.start.clone(),
        query.end.clone(),
    )
    .await
    {
        Ok(value) => value,
        Err(DashboardDailyError::Read(DailyError::Invalid)) => {
            let back = crate::rpt::rpt1001::web_service::dashboard_url(source, kind, 1, page_size)
                .replace("#report-results-title", "");
            return renewed(
                (
                    StatusCode::BAD_REQUEST,
                    Html(
                        crate::rpt::rpt1001::web_ui::dashboard::render_invalid_date_range(
                            back,
                            source.to_owned(),
                            kind.to_owned(),
                            page_size as usize,
                            query.start.clone().unwrap_or_default(),
                            query.end.clone().unwrap_or_default(),
                        ),
                    ),
                ),
                &raw,
                seconds,
            );
        }
        Err(DashboardDailyError::Range | DashboardDailyError::Read(DailyError::Database(_))) => {
            return unavailable();
        }
    };
    let Ok(Some((rows, total))) =
        crate::rpt::rpt1001::api_service::implementation::read_dashboard_summary(
            &crate::rpt::rpt1001::sql_service::summary::PgFilteredSummary {
                pool: state.pool.clone(),
                start: daily.requested_start.clone(),
                end: daily.requested_end.clone(),
            },
            source,
            kind,
        )
        .await
    else {
        return unavailable();
    };
    let rows = rows
        .into_iter()
        .map(
            |row| crate::evi::evi1001::sql_service::storage::EventSummary {
                source_app: row.source_app,
                event_type: row.event_type,
                total: row.total,
            },
        )
        .collect::<Vec<_>>();

    // 導覽連結依同一 Session 的即時來源權限決定，不能依畫面隱藏替代後端 ACL。
    let allow_chat = match require_source_session(&state, &headers, "web_chat").await {
        Ok(_) => true,
        Err(StatusCode::FORBIDDEN) => false,
        Err(status) => return status.into_response(),
    };
    let allow_pet = match require_source_session(&state, &headers, "desktop_pet").await {
        Ok(_) => true,
        Err(StatusCode::FORBIDDEN) => false,
        Err(status) => return status.into_response(),
    };
    let pages = match crate::acl::acl1001::api_router::acl::pages(&state, &raw).await {
        Ok(pages) => pages,
        Err(status) => return status.into_response(),
    };
    let can_export = match crate::acl::acl1001::api_router::acl::allowed(
        &state,
        &raw,
        "/api/v1/events/{source}/export.csv",
        crate::acl::acl1001::api_router::acl::Crud::Read,
    )
    .await
    {
        Ok(allowed) => allowed,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let visible_sources: Vec<String> = [("web_chat", allow_chat), ("desktop_pet", allow_pet)]
        .into_iter()
        .filter(|(_, allowed)| *allowed)
        .map(|(code, _)| code.to_owned())
        .collect();
    let visible_events: Vec<String> = rows.iter().map(|row| row.event_type.clone()).collect();
    let dictionary = match crate::evi::evi1001::sql_service::storage::dashboard_dictionary(
        &state.pool,
        &visible_sources,
        &visible_events,
    )
    .await
    {
        Ok(dictionary) => dictionary,
        Err(_) => return unavailable(),
    };
    let html = crate::rpt::rpt1001::web_ui::dashboard::render_dashboard_with_daily(
        source_label,
        total,
        source,
        kind,
        &rows,
        &digest(&format!("logout:{raw}")),
        allow_chat,
        allow_pet,
        pages,
        can_export,
        dictionary,
        page,
        page_size,
        Some(crate::rpt::rpt1001::web_service::daily_chart_view(
            daily, source, kind, page_size, can_export,
        )),
        recent_week,
    );
    renewed(Html(html), &raw, seconds)
}

async fn summary(
    State(state): State<IngestState>,
    Path(source): Path<String>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (raw, seconds) = require_source_session(&state, &headers, &source).await?;
    if !matches!(source.as_str(), "web_chat" | "desktop_pet") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let rows = crate::rpt::rpt1001::api_service::implementation::read(
        &crate::rpt::rpt1001::sql_service::summary::PgSummary(state.pool.clone()),
        &source,
        "",
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let rows = rows
        .into_iter()
        .map(
            |r| crate::evi::evi1001::sql_service::storage::EventSummary {
                source_app: r.source_app,
                event_type: r.event_type,
                total: r.total,
            },
        )
        .collect::<Vec<_>>();
    Ok(renewed(Json(rows), &raw, seconds))
}

#[derive(Deserialize)]
struct LogoutForm {
    csrf: String,
}

async fn logout(
    State(state): State<IngestState>,
    headers: HeaderMap,
    Form(form): Form<LogoutForm>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }
    let raw = raw_cookie(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    if form.csrf != digest(&format!("logout:{raw}")) {
        return Err(StatusCode::FORBIDDEN);
    }
    sqlx::query("DELETE FROM uac_login_session WHERE token_hash=$1")
        .bind(digest(&raw))
        .execute(&state.pool)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok((
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, "/login"),
            (
                header::SET_COOKIE,
                "analytics_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0",
            ),
        ],
    )
        .into_response())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionSettingsForm {
    idle_seconds: i64,
    csrf: String,
}

async fn session_settings_page(
    State(state): State<IngestState>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (restricted, raw, seconds) = session(&state, &headers).await?;
    if restricted {
        return Err(StatusCode::FORBIDDEN);
    }
    let configured = crate::sso::sso1001::sql_service::settings::read(&state.pool)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let can_update = crate::acl::acl1001::api_router::acl::allowed(
        &state,
        &raw,
        "/settings/session",
        crate::acl::acl1001::api_router::acl::Crud::Update,
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let pages = crate::acl::acl1001::api_router::acl::pages(&state, &raw).await?;
    let html = crate::rpt::rpt1001::web_ui::dashboard::render_session_settings(
        configured,
        digest(&format!("session-settings:{raw}")),
        digest(&format!("logout:{raw}")),
        pages,
        can_update,
    );
    Ok(renewed(Html(html), &raw, seconds))
}

async fn update_session_settings(
    State(state): State<IngestState>,
    headers: HeaderMap,
    Form(form): Form<SessionSettingsForm>,
) -> Result<Response, StatusCode> {
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(ORIGIN) {
        return Err(StatusCode::FORBIDDEN);
    }
    let (restricted, raw, _) = session(&state, &headers).await?;
    if restricted || form.csrf != digest(&format!("session-settings:{raw}")) {
        return Err(StatusCode::FORBIDDEN);
    }
    if !crate::sso::sso1001::api_service::policy::valid_idle_seconds(form.idle_seconds) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // 寫設定前在同一交易鎖定 Session 與帳號，並重新核對權限。
    let row: Option<(String, String, String, bool, bool)> = sqlx::query_as(
        "SELECT u.id,u.user_pd,s.credential_fingerprint,s.restricted,u.is_init_pd
         FROM uac_user u JOIN uac_login_session s ON s.user_id=u.id
         WHERE s.token_hash=$1
           AND s.expires_at>floor(extract(epoch from now()))::bigint
           AND u.user_status='active'
         FOR UPDATE OF u,s",
    )
    .bind(digest(&raw))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let (actor, encoded, fingerprint, restricted, initial) = row.ok_or(StatusCode::UNAUTHORIZED)?;
    if restricted || initial {
        return Err(StatusCode::FORBIDDEN);
    }
    if digest(&encoded) != fingerprint {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let grant: bool =
        sqlx::query_scalar(crate::acl::acl1001::sql_service::permissions::PERMISSION_SQL)
            .bind(digest(&raw))
            .bind("/settings/session")
            .bind("update")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !grant {
        return Err(StatusCode::FORBIDDEN);
    }
    crate::sso::sso1001::sql_service::settings::update(&mut tx, form.idle_seconds)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    sqlx::query(
        "INSERT INTO analytics_account_audit(id,actor_id,target_id,action,result)
         VALUES($1,$2,$2,'set_session_idle','updated')",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(actor)
    .execute(&mut *tx)
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    // 讀回同一政策並再次續期，使回應 Cookie 與資料庫的有效期限一致。
    let (_, raw, seconds) = session(&state, &headers).await?;
    Ok(renewed(Redirect::to("/settings/session"), &raw, seconds))
}

pub fn build(state: IngestState) -> Router {
    let reports = crate::rpt::rpt1001::sql_service::daily::PgDailyReport(state.pool.clone());
    Router::new()
        .route(
            "/assets/source-report.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../../../../assets/server/css/source_report.css"),
                )
            }),
        )
        .route(
            "/navigation",
            get(crate::acl::acl1001::api_router::acl::navigation),
        )
        .route(
            "/settings/session",
            get(session_settings_page).post(update_session_settings),
        )
        .route(
            "/accounts/new",
            get(crate::usr::usr1001::api_router::accounts::page),
        )
        .route(
            "/accounts",
            post(crate::usr::usr1001::api_router::accounts::create),
        )
        .route(
            "/accounts/{id}/disable",
            post(crate::usr::usr1001::api_router::accounts::disable),
        )
        .route(
            "/accounts/{id}/sources",
            post(crate::usr::usr1001::api_router::accounts::update_sources),
        )
        .route(
            "/accounts/viewer-detail",
            get(crate::usr::usr1001::api_router::accounts::viewer_detail),
        )
        .route(
            "/accounts/viewer-audit",
            get(crate::usr::usr1001::api_router::accounts::viewer_audit),
        )
        .route(
            "/accounts/viewer-report-access",
            get(crate::usr::usr1001::api_router::accounts::viewer_report_access),
        )
        .merge(crate::sdm::sdm1001::api_router::routes(state.pool.clone()))
        .merge(crate::acl::acl1001::web_router::routes(
            crate::acl::acl1001::sql_service::permissions::PgPermissionCatalog(state.pool.clone()),
        ))
        .route("/login", get(login_page).post(login))
        .route("/logout", post(logout))
        .route("/change-password", get(change_page).post(change_password))
        .route("/", get(dashboard))
        .route("/dashboard", get(dashboard))
        .route("/api/v1/events/{source}/summary", get(summary))
        .route(
            "/api/v1/events/{source}/export.csv",
            get(crate::rpt::rpt1001::api_router::export::export_summary)
                .layer(axum::Extension(reports.clone())),
        )
        .route(
            "/api/v1/events/{source}/daily.csv",
            get(crate::rpt::rpt1001::api_router::export::export_daily)
                .layer(axum::Extension(reports)),
        )
        .route(
            "/api/v1/events/{source}/summary/{event_type}",
            get(crate::evi::evi1001::api_router::ingestion::source_kind_summary),
        )
        .route(
            "/healthz",
            get(crate::evi::evi1001::api_router::ingestion::health),
        )
        .route(
            "/api/v1/events",
            post(crate::evi::evi1001::api_router::ingestion::ingest),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::acl::acl1001::api_router::acl::require,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            renew_authorized_session,
        ))
        .layer(DefaultBodyLimit::max(4096))
        .layer(axum::middleware::map_response(
            |mut r: Response| async move {
                r.headers_mut()
                    .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
                r
            },
        ))
        .with_state(state)
}
