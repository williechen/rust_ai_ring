use super::super::sql_dto::DailyReport;
use super::super::sql_mapper::DailyStore;

/// 僅允許日期的固定形狀；閏日及範圍仍由資料來源的日期型別驗證。
pub fn date_shape(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && (0..10)
            .filter(|i| ![4, 7].contains(i))
            .all(|i| b[i].is_ascii_digit())
}

/// 依來源、事件類型與可選日期條件取得同一份每日報表讀模型。
///
/// # 輸入與回傳
/// 起訖日期可各自省略；具體日期驗證及資料存取由儲存介面處理。
/// 回傳每日資料與查詢範圍，或原儲存介面的錯誤，不自行改寫篩選條件。
pub async fn load<S: DailyStore>(
    store: &S,
    source: &str,
    kind: &str,
    start: Option<&str>,
    end: Option<&str>,
) -> Result<DailyReport, S::Error> {
    store.read(source, kind, start, end).await
}

pub(crate) enum DashboardDailyError<E> {
    Range,
    Read(E),
}

/// 在服務層解析儀表板的日期模式，再依同一範圍讀取每日資料。
pub(crate) async fn load_dashboard<S: DailyStore>(
    store: &S,
    source: &str,
    kind: &str,
    recent_week: bool,
    start: Option<String>,
    end: Option<String>,
) -> Result<DailyReport, DashboardDailyError<S::Error>> {
    let (start, end) = resolve_range(store, recent_week, start, end)
        .await
        .map_err(|_| DashboardDailyError::Range)?;
    load(store, source, kind, start.as_deref(), end.as_deref())
        .await
        .map_err(DashboardDailyError::Read)
}

pub fn day_window(report: &DailyReport, index: usize) -> Option<(&str, &str)> {
    let start = report.rows.get(index)?.0.as_str();
    let end = report
        .rows
        .get(index + 1)
        .map(|r| r.0.as_str())
        .unwrap_or(&report.end);
    Some((start, end))
}

/// 同一次讀模型同時決定每日CSV資料與日期範圍。
pub async fn csv<S: DailyStore>(
    store: &S,
    source: &str,
    kind: &str,
    start: Option<&str>,
    end: Option<&str>,
) -> Result<String, S::Error> {
    let report = load(store, source, kind, start, end).await?;
    Ok(crate::rpt::rpt1001::api_service::implementation::render_daily(source, kind, &report))
}

async fn recent_week_bounds<S: DailyStore>(store: &S) -> Result<(String, String), S::Error> {
    store.recent_week().await
}

/// Resolve the same UTC date mode for reports and both CSV formats.
pub async fn resolve_range<S: DailyStore>(
    store: &S,
    recent_week: bool,
    start: Option<String>,
    end: Option<String>,
) -> Result<(Option<String>, Option<String>), S::Error> {
    if recent_week {
        let (start, end) = recent_week_bounds(store).await?;
        Ok((Some(start), Some(end)))
    } else {
        Ok((start, end))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn selected_day_uses_next_boundary_and_last_day_keeps_exclusive_end() {
        let r = crate::rpt::rpt1001::sql_dto::DailyReport {
            requested_start: None,
            requested_end: None,
            start: "2026-11-08".into(),
            end: "2026-11-11".into(),
            rows: vec![
                ("2026-11-08".into(), 1),
                ("2026-11-09".into(), 2),
                ("2026-11-10".into(), 0),
            ],
            unknown_dates: 0,
        };
        assert_eq!(
            crate::rpt::rpt1001::api_service::daily::day_window(&r, 1),
            Some(("2026-11-09", "2026-11-10"))
        );
        assert_eq!(
            crate::rpt::rpt1001::api_service::daily::day_window(&r, 2),
            Some(("2026-11-10", "2026-11-11"))
        );
        assert_eq!(
            crate::rpt::rpt1001::api_service::daily::day_window(&r, 3),
            None
        );
    }
}
