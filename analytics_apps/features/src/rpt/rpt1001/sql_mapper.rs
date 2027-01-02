//! Analytics 報表的唯讀查詢介面。

use super::sql_dto::{DailyReport, SummaryRow};

/// 提供最近七日的日期界線，以及指定來源和日期範圍的每日讀模型。
pub trait DailyStore: Sync {
    type Error;
    fn recent_week(
        &self,
    ) -> impl std::future::Future<Output = Result<(String, String), Self::Error>> + Send;

    fn read(
        &self,
        source: &str,
        kind: &str,
        start: Option<&str>,
        end: Option<&str>,
    ) -> impl std::future::Future<Output = Result<DailyReport, Self::Error>> + Send;
}

/// 讀取指定來源及事件類型文字條件的摘要，由介面實作提供日期範圍。
pub trait SummaryStore {
    type Error;
    fn read(
        &self,
        source: &str,
        kind: &str,
    ) -> impl Future<Output = Result<Vec<SummaryRow>, Self::Error>> + Send;
}

/// 來源與事件類型代碼的顯示名稱。
pub trait EventDictionary {
    type Error;
    /// 回傳（分類、代碼、名稱）；只查詢呼叫端指定的代碼。
    fn names(
        &self,
        sources: &[String],
        events: &[String],
    ) -> impl Future<Output = Result<Vec<(String, String, String)>, Self::Error>> + Send;
}
