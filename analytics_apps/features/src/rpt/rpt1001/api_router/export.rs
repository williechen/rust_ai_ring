use crate::evi::evi1001::api_router::ingestion::IngestState;
pub use crate::rpt::rpt1001::api_router::csv::render_csv;
use crate::rpt::rpt1001::api_service::export::{self, ExportError, ExportFilter, ExportKind};
use crate::rpt::rpt1001::sql_service::daily::{DailyError, PgDailyReport};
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
    range: Option<String>,
    #[serde(default)]
    event_type: String,
}

impl From<ExportQuery> for ExportFilter {
    fn from(query: ExportQuery) -> Self {
        Self {
            start: query.start,
            end: query.end,
            range: query.range,
            event_type: query.event_type,
        }
    }
}

/// 匯出 CSV 必須具有有效的人員工作階段；機器服務憑證不能授權匯出。
pub async fn export_summary(
    State(state): State<IngestState>,
    Path(source): Path<String>,
    Query(query): Query<ExportQuery>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (raw, seconds) = require_source_session(&state, &headers, &source).await?;
    let csv = export::export(
        &PgDailyReport(state.pool.clone()),
        &source,
        query.into(),
        ExportKind::Summary,
    )
    .await
    .map_err(export_error)?;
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

pub async fn export_daily(
    State(state): State<IngestState>,
    Path(source): Path<String>,
    Query(query): Query<ExportQuery>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    let (raw, seconds) = require_source_session(&state, &headers, &source).await?;
    let csv = export::export(
        &PgDailyReport(state.pool.clone()),
        &source,
        query.into(),
        ExportKind::Daily,
    )
    .await
    .map_err(export_error)?;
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

fn export_error(error: ExportError<DailyError>) -> StatusCode {
    match error {
        ExportError::Invalid | ExportError::Store(DailyError::Invalid) => StatusCode::BAD_REQUEST,
        ExportError::Store(DailyError::Database(_)) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
