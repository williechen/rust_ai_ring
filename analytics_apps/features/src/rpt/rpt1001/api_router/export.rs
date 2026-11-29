use crate::evi::evi1001::api_router::ingestion::IngestState;
pub use crate::rpt::rpt1001::api_router::csv::render_csv;
use crate::sso::sso1001::api_router::login::require_source_session;

use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use axum::response::Response;

#[derive(Default, serde::Deserialize)]
pub struct ExportQuery {
    start: Option<String>,
    end: Option<String>,
    #[serde(default)]
    event_type: String,
}

/// 匯出 CSV 必須具有有效的人員工作階段；機器服務憑證不能授權匯出。
pub async fn export_summary(
    State(state): State<IngestState>,
    Path(source): Path<String>,
    Query(mut query): Query<ExportQuery>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    query.event_type = query.event_type.trim().to_owned();
    let (raw, seconds) = require_source_session(&state, &headers, &source).await?;
    if !matches!(source.as_str(), "web_chat" | "desktop_pet") {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !query.event_type.is_empty()
        && !crate::evi::evi1001::api_service::input::valid_event_type(&query.event_type)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let csv = crate::rpt::rpt1001::api_service::implementation::csv(
        &crate::rpt::rpt1001::sql_service::summary::PgFilteredSummary {
            pool: state.pool.clone(),
            start: query.start.clone(),
            end: query.end.clone(),
        },
        &source,
        &query.event_type,
    )
    .await
    .map_err(|e| match e {
        crate::rpt::rpt1001::sql_service::daily::DailyError::Invalid => StatusCode::BAD_REQUEST,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    })?;
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().expect("static MIME"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"analytics-{source}-summary.csv\"")
            .parse()
            .expect("source allowlist"),
    );
    Ok(crate::sso::sso1001::api_router::login::renewed(
        response, &raw, seconds,
    ))
}

#[derive(Default, serde::Deserialize)]
pub struct DailyQuery {
    #[serde(default)]
    event_type: String,
    start: Option<String>,
    end: Option<String>,
}
pub async fn export_daily(
    State(state): State<IngestState>,
    Path(source): Path<String>,
    Query(mut query): Query<DailyQuery>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    query.event_type = query.event_type.trim().to_owned();
    let (raw, seconds) = require_source_session(&state, &headers, &source).await?;
    if !matches!(source.as_str(), "web_chat" | "desktop_pet")
        || (!query.event_type.is_empty()
            && !crate::evi::evi1001::api_service::input::valid_event_type(&query.event_type))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let csv = crate::rpt::rpt1001::api_service::daily::csv(
        &crate::rpt::rpt1001::sql_service::daily::PgDailyReport(state.pool.clone()),
        &source,
        &query.event_type,
        query.start.as_deref(),
        query.end.as_deref(),
    )
    .await
    .map_err(|e| match e {
        crate::rpt::rpt1001::sql_service::daily::DailyError::Invalid => StatusCode::BAD_REQUEST,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    })?;
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap(),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"analytics-{source}-daily.csv\"")
            .parse()
            .unwrap(),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    Ok(crate::sso::sso1001::api_router::login::renewed(
        response, &raw, seconds,
    ))
}
