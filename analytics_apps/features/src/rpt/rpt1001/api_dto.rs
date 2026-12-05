//! 報表匯出的 HTTP 查詢欄位。

/// 接收可選日期、模式及事件類型文字，缺少事件類型時沿用空篩選。
#[derive(Default, serde::Deserialize)]
pub struct ExportQuery {
    pub(crate) start: Option<String>,
    pub(crate) end: Option<String>,
    pub(crate) range: Option<String>,
    #[serde(default)]
    pub(crate) event_type: String,
}
