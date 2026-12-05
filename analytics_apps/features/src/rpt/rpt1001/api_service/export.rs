//! 報表 CSV 匯出的來源、事件類型與日期條件。

use std::future::Future;

use super::daily::{self, DailyStore};
use super::implementation::{SummaryRow, render_csv};

/// 匯出使用的篩選條件，從經授權的 HTTP 請求取得。
pub(crate) struct ExportFilter {
    pub start: Option<String>,
    pub end: Option<String>,
    pub range: Option<String>,
    pub event_type: String,
}

/// 提供摘要與每日匯出所需的報表資料能力。
pub(crate) trait ExportStore: DailyStore {
    fn summary_rows(
        &self,
        source: &str,
        event_type: &str,
        start: Option<String>,
        end: Option<String>,
    ) -> impl Future<Output = Result<Vec<SummaryRow>, Self::Error>> + Send;
}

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
pub(crate) async fn export<S: ExportStore>(
    store: &S,
    source: &str,
    filter: ExportFilter,
    kind: ExportKind,
) -> Result<String, ExportError<S::Error>> {
    let event_type = filter.event_type.trim();
    if !matches!(source, "web_chat" | "desktop_pet")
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
        ExportKind::Summary => store
            .summary_rows(source, event_type, start, end)
            .await
            .map(|rows| {
                render_csv(
                    rows.iter()
                        .map(|row| (row.source_app.as_str(), row.event_type.as_str(), row.total)),
                )
            }),
        ExportKind::Daily => {
            daily::csv(store, source, event_type, start.as_deref(), end.as_deref()).await
        }
    }
    .map_err(ExportError::Store)
}
