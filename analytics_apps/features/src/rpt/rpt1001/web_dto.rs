//! 每日報表所需的呈現資料，供圖表與表格共用。

/// 一筆 UTC 日期的事件數與可操作入口。
pub(crate) struct DailyChartPoint {
    pub date: String,
    pub count: i64,
    pub detail_href: String,
    pub export_href: Option<String>,
}

/// 每日報表的畫面資料，含實際區間、使用者指定界線及明細列。
pub(crate) struct DailyChartView {
    pub requested_start: Option<String>,
    pub requested_end: Option<String>,
    pub start: String,
    pub end: String,
    pub points: Vec<DailyChartPoint>,
    pub unknown_dates: i64,
}
