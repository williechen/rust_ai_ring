//! RPT1001 來源事件報表主頁與彙總讀取的 HTTP 入口。
use super::source::require_source_session;
use crate::common::access::{renewed, session};
use crate::config::state::AppState;
use axum::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::Html;
use axum::response::IntoResponse;
use axum::response::Redirect;
use axum::response::Response;
use serde::Deserialize;
use shared::auth::token_digest as digest;

#[derive(Default, Deserialize)]
pub(crate) struct DashboardSourceQuery {
    range: Option<String>,
    source: Option<String>,
    event_type: Option<String>,
    page: Option<usize>,
    page_size: Option<usize>,
    start: Option<String>,
    end: Option<String>,
}

pub(crate) async fn dashboard(
    State(state): State<AppState>,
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
        return renewed(&state, Redirect::to("/sso/sso1002/index"), &raw, seconds);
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
        && (!crate::common::event_type::valid_event_type(kind) || kind.contains('\0'))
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
            "/rpt/rpt1001/index?source={source}&event_type={}",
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
            &state,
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
                &state,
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
    let pages = match state.permissions.pages(&raw).await {
        Ok(pages) => pages,
        Err(error) => return StatusCode::from(error).into_response(),
    };
    let can_export = match state
        .permissions
        .allowed(
            &raw,
            "/rpt/rpt1001/rat/export-summary/{source}",
            crate::common::access::Crud::Read,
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
    let dictionary = match crate::rpt::rpt1001::api_service::implementation::read_dictionary(
        &crate::rpt::rpt1001::sql_service::summary::PgSummary(state.pool.clone()),
        &visible_sources,
        &rows,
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
    renewed(&state, Html(html), &raw, seconds)
}

pub(crate) async fn summary(
    State(state): State<AppState>,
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
    Ok(renewed(&state, Json(rows), &raw, seconds))
}

/// 依來源與事件類型讀取彙總；先驗人員 Session，再驗輸入，最後才讀統計。
pub(crate) async fn source_kind_summary(
    State(state): State<AppState>,
    axum::extract::Path((source, event_type)): axum::extract::Path<(String, String)>,
    headers: HeaderMap,
) -> Result<axum::response::Response, StatusCode> {
    // 先驗人員 Session，再驗來源／事件類型，最後才碰統計資料。
    let (raw, seconds) = require_source_session(&state, &headers, &source).await?;
    if !matches!(source.as_str(), "web_chat" | "desktop_pet") {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !crate::common::event_type::valid_event_type(&event_type) || event_type.contains('\0') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let rows = crate::rpt::rpt1001::api_service::implementation::read(
        &crate::rpt::rpt1001::sql_service::summary::PgSummary(state.pool.clone()),
        &source,
        &event_type,
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(renewed(&state, Json(rows), &raw, seconds))
}

#[cfg(test)]
mod source_kind_summary_tests {
    use super::*;
    use crate::evi::evi1001::api_service::IngestTokens;
    use axum::http::header::AUTHORIZATION;
    use sqlx::PgPool;
    use std::sync::Arc;

    fn state(pool: PgPool) -> AppState {
        AppState::new(
            pool,
            Arc::new(IngestTokens {
                chat: "fixture-chat-only".into(),
                pet: "fixture-pet-only".into(),
            }),
        )
    }

    fn headers(token: &str) -> HeaderMap {
        let mut value = HeaderMap::new();
        value.insert(AUTHORIZATION, format!("Bearer {token}").parse().unwrap());
        value
    }

    #[tokio::test]
    async fn source_token_alone_cannot_read_even_before_database_access() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://fixture:fixture@127.0.0.1:1/unused")
            .unwrap();
        pool.close().await;
        let state = state(pool);
        for (source, kind) in [
            ("web_chat", "chat.message.persisted"),
            ("desktop_pet", "chat.message.persisted"),
            ("unknown", "chat.message.persisted"),
            ("web_chat", " "),
        ] {
            let result = source_kind_summary(
                State(state.clone()),
                Path((source.into(), kind.into())),
                headers("fixture-chat-only"),
            )
            .await;
            assert_eq!(result.unwrap_err(), StatusCode::UNAUTHORIZED);
        }
    }
}
