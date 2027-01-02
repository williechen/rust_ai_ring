pub(crate) fn encode_query_component(value: &str) -> String {
    let mut result = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            result.push(char::from(byte));
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}

/// 報表導覽保留來源、模糊查詢文字和每頁筆數，不自動跳至結果區。
pub(crate) fn dashboard_url(
    source: &str,
    event_type: &str,
    page: usize,
    page_size: usize,
) -> String {
    format!(
        "/rpt/rpt1001/index?source={}&event_type={}&page={page}&page_size={page_size}",
        encode_query_component(source),
        encode_query_component(event_type)
    )
}

/// 以相同查詢編碼規則建立受人員授權保護的 CSV 匯出連結。
pub(crate) fn export_csv_url(source: &str, event_type: &str) -> String {
    if event_type.is_empty() {
        format!("/rpt/rpt1001/rat/export-summary/{source}")
    } else {
        format!(
            "/rpt/rpt1001/rat/export-summary/{source}?event_type={}",
            encode_query_component(event_type)
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::rpt::rpt1001::web_service::encode_query_component;

    #[test]
    fn existing_csv_url_contract_keeps_utf8_and_reserved_characters() {
        assert_eq!(
            encode_query_component("a &中文"),
            "a%20%26%E4%B8%AD%E6%96%87"
        );
        assert_eq!(encode_query_component("a-b_c.~"), "a-b_c.~");
        assert_eq!(encode_query_component("<script>"), "%3Cscript%3E");
    }
}

#[cfg(test)]
mod export_url_refactor_tests {
    use crate::rpt::rpt1001::web_service::*;

    #[test]
    fn csv_url_keeps_exact_kind_and_no_filter_contract() {
        assert_eq!(
            export_csv_url("web_chat", ""),
            "/rpt/rpt1001/rat/export-summary/web_chat"
        );
        assert_eq!(
            export_csv_url("desktop_pet", "pet.中文 &"),
            "/rpt/rpt1001/rat/export-summary/desktop_pet?event_type=pet.%E4%B8%AD%E6%96%87%20%26"
        );
    }
}

/// 報表導覽保持日期模式，由伺服器依目前 UTC 重算相對七天。
pub(crate) fn report_view_url(
    source: &str,
    event_type: &str,
    page: usize,
    page_size: usize,
    range: &Option<(String, String)>,
    recent_week: bool,
) -> String {
    let url = dashboard_url(source, event_type, page, page_size);
    if recent_week {
        format!("{url}&range=week")
    } else {
        with_date_range(url, range)
    }
}

/// CSV links preserve the date mode chosen on the report.
pub(crate) fn report_export_url(
    source: &str,
    kind: &str,
    daily: bool,
    recent_week: bool,
    range: &Option<(String, String)>,
) -> String {
    let url = if daily {
        let base = format!("/rpt/rpt1001/rat/export-daily-report/{source}");
        if kind.is_empty() {
            base
        } else {
            format!("{base}?event_type={}", encode_query_component(kind))
        }
    } else {
        export_csv_url(source, kind)
    };
    if recent_week {
        let separator = if url.contains('?') { "&" } else { "?" };
        format!("{url}{separator}range=week")
    } else {
        with_date_range(url, range)
    }
}

/// 日期參數放在片段識別前，舊URL契約在沒有日期情境時保持原值。
pub(crate) fn with_date_range(url: String, range: &Option<(String, String)>) -> String {
    let Some((start, end)) = range else {
        return url;
    };
    let (base, fragment) = url
        .split_once('#')
        .map(|(a, b)| (a, Some(b)))
        .unwrap_or((&url, None));
    format!(
        "{base}{}start={}&end={}{}",
        if base.contains('?') { "&" } else { "?" },
        crate::rpt::rpt1001::web_service::encode_query_component(start),
        crate::rpt::rpt1001::web_service::encode_query_component(end),
        fragment
            .map(|f| format!(
                "#{}",
                if f == "report-results-title" {
                    "daily-chart-title"
                } else {
                    f
                }
            ))
            .unwrap_or_default()
    )
}

pub(crate) fn daily_report_links(
    report: &crate::rpt::rpt1001::sql_dto::DailyReport,
    source: &str,
    kind: &str,
    page_size: usize,
) -> Vec<String> {
    let source = encode_query_component(source);
    let kind = encode_query_component(kind);
    (0..report.rows.len()).map(|index| {
        let (start, end) = crate::rpt::rpt1001::api_service::daily::day_window(report, index)
            .expect("每日列存在");
        format!("/rpt/rpt1001/index?source={source}&event_type={kind}&start={start}&end={end}&page=1&page_size={page_size}#daily-chart-title")
    }).collect()
}

/// 依明細列的 UTC 邊界建立各日下載連結，保留已套用的模糊文字。
pub(crate) fn daily_export_links(
    report: &crate::rpt::rpt1001::sql_dto::DailyReport,
    source: &str,
    kind: &str,
) -> Vec<String> {
    (0..report.rows.len())
        .map(|index| {
            let (start, end) = crate::rpt::rpt1001::api_service::daily::day_window(report, index)
                .expect("每日列存在");
            report_export_url(
                source,
                kind,
                true,
                false,
                &Some((start.to_owned(), end.to_owned())),
            )
        })
        .collect()
}

/// 將報表讀模型轉成畫面資料，共用日期鑽取與下載連結。
pub(crate) fn daily_chart_view(
    report: crate::rpt::rpt1001::sql_dto::DailyReport,
    source: &str,
    kind: &str,
    page_size: usize,
    can_export: bool,
) -> crate::rpt::rpt1001::web_dto::DailyChartView {
    use crate::rpt::rpt1001::web_dto::{DailyChartPoint, DailyChartView};

    let detail_links = daily_report_links(&report, source, kind, page_size);
    let mut export_links =
        can_export.then(|| daily_export_links(&report, source, kind).into_iter());
    let points = report
        .rows
        .into_iter()
        .zip(detail_links)
        .map(|((date, count), detail_href)| DailyChartPoint {
            date,
            count,
            detail_href,
            export_href: export_links.as_mut().and_then(Iterator::next),
        })
        .collect();

    DailyChartView {
        requested_start: report.requested_start,
        requested_end: report.requested_end,
        start: report.start,
        end: report.end,
        points,
        unknown_dates: report.unknown_dates,
    }
}

pub(crate) fn summary_count_label(source_label: &str, event_type: &str, total: i64) -> String {
    if event_type.is_empty() {
        format!("{source_label} 全部事件類型：{total} 筆已提交事件")
    } else {
        format!("{source_label} 事件類型「{event_type}」：{total} 筆已提交事件")
    }
}

#[cfg(test)]
mod summary_label_tests {
    use super::summary_count_label;
    #[test]
    fn committed_count_caption_preserves_source_kind_and_zero() {
        assert_eq!(
            summary_count_label("Chat", "", 2),
            "Chat 全部事件類型：2 筆已提交事件"
        );
        assert_eq!(
            summary_count_label("Pet", "pet.睡覺", 0),
            "Pet 事件類型「pet.睡覺」：0 筆已提交事件"
        );
    }
}

/// 報表清單的分頁位置；頁碼超出範圍時收斂到有效頁。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PageWindow {
    pub(crate) page: usize,
    pub(crate) page_size: usize,
    pub(crate) total_pages: usize,
    pub(crate) offset: usize,
}

impl PageWindow {
    pub(crate) fn from_count(total: usize, requested_page: usize, requested_size: usize) -> Self {
        let page_size = requested_size.max(1);
        let total_pages = total.saturating_sub(1) / page_size + 1;
        let page = requested_page.clamp(1, total_pages);
        Self {
            page,
            page_size,
            total_pages,
            offset: (page - 1) * page_size,
        }
    }
}

#[cfg(test)]
mod page_window_tests {
    use super::*;
    #[test]
    fn empty_and_out_of_range_pages_clamp() {
        assert_eq!(
            PageWindow::from_count(0, 999, 25),
            PageWindow {
                page: 1,
                page_size: 25,
                total_pages: 1,
                offset: 0
            }
        );
        assert_eq!(
            PageWindow::from_count(27, 999, 25),
            PageWindow {
                page: 2,
                page_size: 25,
                total_pages: 2,
                offset: 25
            }
        );
        assert_eq!(PageWindow::from_count(27, 0, 25).offset, 0);
        assert_eq!(PageWindow::from_count(25, 2, 25).total_pages, 1);
        assert_eq!(
            PageWindow::from_count(usize::MAX, usize::MAX, 1).offset,
            usize::MAX - 1
        );
    }
}
