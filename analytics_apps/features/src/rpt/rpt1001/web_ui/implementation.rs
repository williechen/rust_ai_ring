use crate::rpt::rpt1001::web_dto::{DailyChartPoint, DailyChartView};
use leptos::prelude::*;

#[component]
pub(crate) fn RefreshReportLink(href: String) -> impl IntoView {
    view! { <a class="report-refresh" href=href>"重新整理報表"</a> }
}

#[component]
pub(crate) fn FirstReportPageLink(href: String) -> impl IntoView {
    view! { <a href=href>"回到第一頁"</a> }
}

/// 呈現可修正的報表查詢條件，供日期錯誤與文字錯誤畫面共用。
///
/// # 輸入與回傳
/// 接收來源、事件類型、日期、最近 7 天選擇、每頁筆數及表單名稱，回傳明確提交的 GET 表單。
/// 查詢文字仍採模糊比對，修改條件後從第一頁查詢，不自動移動頁面位置。
#[component]
pub(crate) fn InvalidDateForm(
    #[prop(default = "修正日期查詢")] label: &'static str,
    source: String,
    event_type: String,
    page_size: usize,
    start: String,
    end: String,
    #[prop(optional)] recent_week: bool,
) -> impl IntoView {
    view! {
        <form class="report-filters"
            action="/dashboard"
            method="get"
            aria-label=label>
            <input type="hidden" name="source" value=source/>
            <input type="hidden" name="page_size" value=page_size.to_string()/>
            <input type="hidden" name="page" value="1"/>
            <div class="report-field">
                <label for="event-type">"事件類型（模糊查詢）"</label>
                <input id="event-type" name="event_type" value=event_type/>
            </div>
            {recent_week.then(|| view! {
                <label class="report-hint">
                    <input type="checkbox" name="range" value="week" checked=true/>
                    "最近 7 天（取消勾選可改用日期欄位）"
                </label>
            })}
            <div class="report-field">
                <label for="report-start">"起日"</label>
                <input id="report-start" type="date" name="start" value=start/>
            </div>
            <div class="report-field">
                <label for="report-end">"迄日"</label>
                <input id="report-end" type="date" name="end" value=end/>
            </div>
            <div class="report-actions">
                <button class="report-primary" type="submit">"修正並查詢"</button>
            </div>
        </form>
    }
}

#[component]
pub(crate) fn SourceForbidden() -> impl IntoView {
    view! {
        <main class="report-unavailable">
            <section class="report-card" role="alert">
                <h1>"無法檢視此來源"</h1>
                <p>"您沒有此來源的檢視權限。可返回報表，由伺服器重新確認可用來源；若皆未授權，請聯絡管理員。"</p>
                <a class="report-export" href="/dashboard">"返回可用報表"</a>
            </section>
        </main>
    }
}

#[component]
pub(crate) fn InvalidPaginationForm(
    source: String,
    event_type: String,
    page: usize,
    page_size: usize,
    start: String,
    end: String,
) -> impl IntoView {
    view! {
        <form class="report-filters" action="/dashboard" method="get" aria-label="修正分頁查詢">
            <input type="hidden" name="source" value=source/>
            <div class="report-field">
                <label for="event-type">"事件類型（模糊查詢）"</label>
                <input id="event-type" name="event_type" value=event_type/>
            </div>
            <div class="report-field">
                <label for="report-start">"起日"</label>
                <input id="report-start" name="start" type="date" value=start/>
            </div>
            <div class="report-field">
                <label for="report-end">"迄日"</label>
                <input id="report-end" name="end" type="date" value=end/>
            </div>
            <div class="report-field">
                <label for="report-page">"頁碼"</label>
                <input id="report-page" name="page" type="number" min="1" required value=page.to_string()/>
            </div>
            <div class="report-field">
                <label for="report-page-size">"每頁筆數"</label>
                <select id="report-page-size" name="page_size">
                    {[10usize,25,50].into_iter().map(|size| view! {
                        <option value=size.to_string() selected=size==page_size>{size.to_string()}</option>
                    }).collect_view()}
                </select>
            </div>
            <div class="report-actions">
                <button class="report-primary" type="submit">"修正並查詢"</button>
            </div>
        </form>
    }
}

#[component]
pub(crate) fn DailyChart(report: DailyChartView, can_export: bool) -> impl IntoView {
    let maximum = report
        .points
        .iter()
        .map(|row| row.count)
        .max()
        .unwrap_or(0)
        .max(1);

    let has_daily_events = report.points.iter().any(|row| row.count > 0);
    let zero_dates = report.points.iter().filter(|row| row.count == 0).count();
    let has_daily_events = zero_dates < report.points.len();
    let unknowable = report.unknown_dates > 0 && !has_daily_events;

    let caption = format!(
        "{} 至 {}（迄日不含）· UTC · 依事件發生日期",
        report.start, report.end
    );

    view! {
        <section class="report-card daily-report"
            aria-labelledby="daily-chart-title">
            <h3 id="daily-chart-title">"每日事件趨勢"</h3>
            <p>{caption}</p>
            { (report.unknown_dates>0).then(||view!{
                <p class="daily-warning"
                    role="status">
                    {format!("此來源／事件類型共有 {} 筆缺少發生時間，日期無法判定，未納入圖表；此圖不是完整期間統計。",report.unknown_dates)}
                </p>
            }) }
            {if unknowable {
                view!{<p>"目前沒有可依發生日期分析的資料，不以接收日期或假零值補圖。"</p>}.into_any()
            } else {
                view!{
                    <figure class="daily-figure"
                        aria-label="每日已提交事件數圖表">
                        <div class="daily-axis">{format!("每日事件數（筆）· 刻度 0–{maximum}")}</div>
                        <div class="daily-bars"
                            style=format!("grid-template-columns:repeat({},minmax(32px,1fr))",report.points.len())>
                            {report.points.iter().map(|row| {
                                let DailyChartPoint { date, count, detail_href, .. } = row;
                                view!{
                                <div class="daily-column"
                                    title=format!("{date}：{count} 筆")>
                                    <strong>{*count}</strong>
                                    <div class="daily-bar"
                                        style=format!("height:{}px",(*count as f64/maximum as f64*180.0))></div>
                                     <a href=detail_href.clone()
                                        aria-label=format!("查看 {date} 每日分析")>{date[5..].to_owned()}</a>
                                </div>}}).collect_view()
                            }
                        </div>
                        <figcaption>
                            "日期 · UTC；只含明確發生時間的已提交事件"
                        </figcaption>
                    </figure>
                }.into_any()}}
            <details>
                <summary>"每日數據明細"</summary>
                <input id="report-hide-zero-days" type="checkbox" />
                <label for="report-hide-zero-days">"只顯示有事件的日期"</label>
                 {(has_daily_events && zero_dates > 0).then(|| view! {
                    <p class="daily-hidden-date-count">
                        {format!("已隱藏 {zero_dates} 個零事件日期")}
                    </p>
                })}
                {(!has_daily_events).then(|| view! {
                    <p class="daily-no-events">
                        {if unknowable { "目前沒有可按日期統計的事件。" } else { "此日期範圍沒有事件。" }}
                    </p>
                })}
                <table>
                    <thead>
                        <tr>
                            <th>"日期（UTC）"</th>
                            <th>"事件數"</th>
                            {can_export.then(|| view! { <th scope="col">"下載"</th> })}
                        </tr>
                    </thead>
                    <tbody>
                      {report.points.into_iter().map(|row| {
                        let DailyChartPoint { date, count, detail_href, export_href } = row;
                        let label = format!("匯出 {date} CSV");
                        let date_attribute = date.clone();
                        view! {
                             <tr class=if count == 0 { "daily-empty-date" } else { "" }>
                                <td>
                                    <a href=detail_href data-report-day=date_attribute>{date}</a>
                                </td>
                                <td>{count}</td>
                                {export_href.map(|href| view! {
                                   <td><a href=href aria-label=label>"匯出此日 CSV"</a></td>
                                })}
                            </tr>
                        }
                    }).collect_view()}
                    </tbody>
                </table>
            </details>
        </section>
    }
}
