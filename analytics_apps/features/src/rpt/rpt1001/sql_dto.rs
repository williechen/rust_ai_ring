//! 報表查詢的資料列與日期範圍。

/// 每日統計資料與計算所用的日期界線。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyReport {
    pub requested_start: Option<String>,
    pub requested_end: Option<String>,
    pub start: String,
    pub end: String,
    pub rows: Vec<(String, i64)>,
    pub unknown_dates: i64,
}

/// 單一來源、事件種類的統計摘要列。
#[derive(Debug, serde::Serialize, sqlx::FromRow, PartialEq, Eq)]
pub struct SummaryRow {
    pub source_app: String,
    pub event_type: String,
    pub total: i64,
}
