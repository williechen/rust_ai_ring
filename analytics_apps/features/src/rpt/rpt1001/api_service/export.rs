//! 報表 CSV 匯出的來源、事件類型與日期條件。
use super::{daily, implementation};
use crate::rpt::rpt1001::api_dto::ExportQuery;
use crate::rpt::rpt1001::sql_mapper::{DailyStore, SummaryStore};

/// 將呼叫條件錯誤與儲存錯誤分開，供入口對應既有 HTTP 回應。
pub(crate) enum ExportError<E> {
    Invalid,
    Store(E),
}

/// 報表匯出格式，對應既有摘要與每日入口。
pub(crate) enum ExportKind {
    Summary,
    Daily,
}

/// 驗證來源及事件類型，解析日期後用指定格式輸出 CSV。
/// 儲存錯誤由呼叫端轉成既有回應，不在此接觸 HTTP 或 PostgreSQL。
pub(crate) async fn export<D, S>(
    store: &D,
    summary_for_range: impl FnOnce(Option<String>, Option<String>) -> S,
    source: &str,
    filter: ExportQuery,
    kind: ExportKind,
) -> Result<String, ExportError<D::Error>>
where
    D: DailyStore,
    S: SummaryStore<Error = D::Error>,
{
    let event_type = filter.event_type.trim();
    if !matches!(source, "web_chat" | "desktop_pet")
        || event_type.contains('\0')
        || (!event_type.is_empty()
            && !crate::evi::evi1001::api_service::input::valid_event_type(event_type))
    {
        return Err(ExportError::Invalid);
    }
    let (start, end) = daily::resolve_range(
        store,
        filter.range.as_deref() == Some("week"),
        filter.start,
        filter.end,
    )
    .await
    .map_err(ExportError::Store)?;
    match kind {
        ExportKind::Summary => {
            implementation::csv(&summary_for_range(start, end), source, event_type).await
        }
        ExportKind::Daily => {
            daily::csv(store, source, event_type, start.as_deref(), end.as_deref()).await
        }
    }
    .map_err(ExportError::Store)
}
