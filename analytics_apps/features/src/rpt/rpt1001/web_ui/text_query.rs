use crate::rpt::rpt1001::web_ui::implementation::InvalidDateForm;
use leptos::prelude::*;

/// 呈現查詢文字無效時可直接修改的報表表單。
///
/// # 輸入與回傳
/// 接收已授權來源、原文字草稿、每頁筆數、起訖日期及最近 7 天選擇，回傳經跳脫處理的 HTML。
/// NUL 只從可編輯草稿移除，其餘內容保留，待使用者明確提交後才重新查詢。
///
/// # 限制
/// 本函式只呈現畫面，不查詢資料、不決定來源權限，也不續期工作階段。
pub(crate) fn render_invalid_text(
    source: String,
    event_type: String,
    page_size: usize,
    start: String,
    end: String,
    recent_week: bool,
) -> String {
    // 只移除無法安全呈現在輸入欄位中的 NUL，其餘查詢草稿保留供使用者修正。
    let event_type = event_type.replace('\0', "");
    format!("<!doctype html>{}",view! {
        <html lang="zh-Hant"><head><meta charset="utf-8"/>
            <meta name="viewport" content="width=device-width, initial-scale=1"/>
            <title>"查詢文字無效"</title>
            <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
            <link rel="stylesheet" href="/assets/source-report.css"/>
        </head><body><main class="report-unavailable"><section class="report-card" role="alert">
            <h1>"查詢文字無效"</h1>
            <p>"事件類型限128個UTF-8位元組且不可含NUL。請修改文字後重新查詢；NUL已從草稿移除。"</p>
            <InvalidDateForm source event_type page_size start end recent_week label="修正文字查詢"/>
        </section></main></body></html>
    }.to_html())
}
