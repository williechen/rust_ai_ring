use crate::rpt::rpt1001::web_dto::DailyChartView;
use crate::rpt::rpt1001::web_service::{report_export_url, report_view_url};
use std::collections::BTreeMap;

use crate::sam::sam1001::web_ui::navigation::NavigationPage;
use leptos::prelude::*;

use crate::evi::evi1001::sql_service::storage::EventSummary;

use crate::common::web::management::ManagementShell;
use crate::rpt::rpt1001::api_service::implementation::PageWindow;
use crate::rpt::rpt1001::web_service::dashboard_url;

use crate::rpt::rpt1001::web_service::summary_count_label;
pub use crate::sso::sso1001::web_ui::implementation::render_login;
pub use crate::sso::sso1001::web_ui::implementation::render_login_result;

/// 只格式化既有篩選文案，不影響來源與事件類型的授權。
fn filter_description(event_type: &str) -> String {
    if event_type.is_empty() {
        "全部事件類型".to_owned()
    } else {
        format!("事件類型包含：{event_type}")
    }
}

#[component]
fn DashboardView(
    source_label: &'static str,
    total: i64,
    source: String,
    event_type: String,
    rows: Vec<(String, i64)>,
    logout_csrf: String,
    allow_chat: bool,
    allow_pet: bool,
    pages: Vec<NavigationPage>,
    can_export: bool,
    dictionary: Vec<(String, String, String)>,
    page: usize,
    page_size: usize,
    total_kinds: usize,
    total_pages: usize,
    daily: Option<DailyChartView>,
    recent_week: bool,
) -> impl IntoView {
    let range_start = daily.as_ref().map(|r| r.start.clone()).unwrap_or_default();
    let legacy_open = daily.is_none();
    let has_range = !range_start.is_empty();

    let form_start = daily
        .as_ref()
        .and_then(|r| r.requested_start.clone())
        .unwrap_or_default();

    let form_end = daily
        .as_ref()
        .and_then(|r| r.requested_end.clone())
        .unwrap_or_default();

    let date_range = daily
        .as_ref()
        .map(|_| (form_start.clone(), form_end.clone()));

    let mut sources = BTreeMap::new();
    let mut events = BTreeMap::new();
    for (category, key, label) in dictionary {
        match category.as_str() {
            "source_app" => {
                sources.insert(key, label);
            }
            "event_type" => {
                events.insert(key, label);
            }
            _ => {}
        }
    }
    let selected_source = sources
        .get(&source)
        .cloned()
        .unwrap_or_else(|| source_label.to_owned());
    let source_options = [
        ("web_chat", "Chat", allow_chat),
        ("desktop_pet", "Pet", allow_pet),
    ]
    .into_iter()
    .filter(|(_, _, allowed)| *allowed)
    .map(|(id, fallback, _)| {
        let name = sources
            .get(id)
            .map(|label| format!("{label} · {id}"))
            .unwrap_or_else(|| fallback.into());
        let selected = source == id;
        view! { <option value=id selected=selected>{name}</option> }
    })
    .collect_view();
    let visible_kinds = rows
        .iter()
        .map(|(kind, _)| kind.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let event_suggestions = events
        .iter()
        .filter(|(code, _)| visible_kinds.contains(code.as_str()))
        .map(|(code, label)| {
            view! {
                <option value=code.clone() label=label.clone()>{label.clone()}</option>
            }
        })
        .collect_view();
    let all_dates_url =
        dashboard_url(&source, &event_type, 1, page_size).replace("#report-results-title", "");
    let clear_url = report_view_url(&source, "", 1, page_size, &date_range, recent_week);
    let refresh_url = report_view_url(
        &source,
        &event_type,
        page,
        page_size,
        &date_range,
        recent_week,
    );
    let export_url = report_export_url(&source, &event_type, false, recent_week, &date_range);
    let recent_url = format!(
        "{}&range=week",
        dashboard_url(&source, &event_type, 1, page_size)
    );
    let filter_description = filter_description(&event_type);

    let count_label = summary_count_label(source_label, &event_type, total);
    let kinds = total_kinds;
    let filter_source = source.clone();
    let page_url = |next| {
        report_view_url(
            &source,
            &event_type,
            next,
            page_size,
            &date_range,
            recent_week,
        )
    };
    let first_url =
        (page > 1).then(|| page_url(1).replace("#daily-chart-title", "#report-results-title"));
    let previous_url = (page > 1).then(|| page_url(page - 1));
    let next_url = (page < total_pages).then(|| page_url(page + 1));

    view! {
    <html lang="zh-Hant">
        <head>
            <meta charset="utf-8"/>
            <meta name="viewport" content="width=device-width, initial-scale=1"/>
            <title>"Analytics 管理後台"</title>
            <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
            <link rel="stylesheet" href="/assets/source-report.css"/>
        </head>
        <body>
            <ManagementShell pages logout_csrf>
                <div class="source-report">
                    <header class="report-heading">
                        <p>"資訊分析"</p>
                        <h2>"來源分析"</h2>
                    </header>
                    <section class="report-card"
                        aria-labelledby="report-filters-title">
                        <h3 id="report-filters-title">"查詢條件"</h3>
                        <form class="report-filters"
                            method="get"
                            action="/rpt/rpt1001/index">
                            <div class="report-field">
                                <label for="analytics-source">"來源"</label>
                                <select id="analytics-source"
                                    name="source">{source_options}</select>
                            </div>
                            <div class="report-field">
                                <label for="event-type">"事件類型（模糊查詢）"</label>
                                <input
                                    id="event-type"
                                    list="report-event-types"
                                    name="event_type"
                                    value=event_type.clone()
                                    maxlength="128"
                                    placeholder="例如 chat.message.persisted"
                                />
                                <p>"輸入事件代碼或名稱的部分文字，不分英文大小寫。"</p>
                            </div>
                            <div class="report-field">
                                <label for="report-start">"起日（UTC）"</label>
                                <input id="report-start" type="date" name="start" value=form_start.clone()/>
                            </div>
                            <div class="report-field">
                                <label for="report-end">"迄日（UTC，不含）"</label>
                                <input id="report-end" type="date" name="end" value=form_end.clone()/>
                            </div>
                            <p class="date-query-help">"日期可不填；只填起日查該日起，只填迄日查該日前。"</p>
                            <datalist id="report-event-types">{event_suggestions}</datalist>
                            <div class="report-field">
                                <label for="report-page-size">"每頁筆數"</label>
                                <select id="report-page-size"
                                    name="page_size">
                                    {[10, 25, 50].into_iter().map(|size| view! {
                                        <option value=size.to_string()
                                            selected=size==page_size>{size}</option>
                                        }).collect_view()}
                                </select>
                            </div>
                            <div class="report-actions">
                                <button type="submit"
                                    class="report-primary">"篩選"</button>
                                <a href=clear_url>"清除篩選"</a>
                                <crate::rpt::rpt1001::web_ui::implementation::RefreshReportLink href=refresh_url/>
                                <a href=all_dates_url class="all-dates">"全部日期"</a>
                                <a href=recent_url class="recent-week">"最近7天"</a>
                            </div>
                        </form>
                    </section>
                    {daily.map(|report|{
                        let url = report_export_url(&source, &event_type, true, recent_week, &date_range);
                        view!{
                            <crate::rpt::rpt1001::web_ui::implementation::DailyChart report can_export/>
                            {can_export.then(||view!{
                                <a class="report-export daily-export"
                                    href=url>
                                    "匯出每日圖表 CSV"
                                </a>
                            })}
                        }
                    })}
                    <details class="legacy-statistics"
                        open=legacy_open>
                        <summary>"類型統計與CSV明細（相同查詢條件）"</summary>
                        <section class="report-card"
                            aria-labelledby="report-results-title">
                            <header class="report-results-head">
                                <div>
                                    <h3 id="report-results-title"
                                        tabindex="-1">"查詢結果"</h3>
                                    <p>{filter_description}</p>
                                </div>
                                {can_export.then(|| view! { <a class="report-export" href=export_url>"匯出目前篩選 CSV"</a> })}
                            </header>
                            <div class="report-summary">
                                <p class="summary-count"
                                    aria-live="polite">{count_label}</p>
                                <span>{format!("{kinds} 個事件類型")}</span>
                            </div>
                            <div class="report-table-wrap"
                                role="region"
                                aria-label="事件類型明細"
                                tabindex="0">
                                <table>
                                    <caption>"已提交事件類型明細"</caption>
                                    <thead>
                                        <tr>
                                            <th scope="col">"事件類型"</th>
                                            <th scope="col">"已提交筆數"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                    {rows.into_iter().map(|(kind, count)| {
                                        let detail_url = report_view_url(&filter_source, &kind, 1, page_size, &date_range, recent_week);
                                        let label = events.get(&kind).filter(|label| *label != &kind).cloned();
                                        view! {
                                            <tr>
                                                <td>
                                                    <a href=detail_url
                                                        class="report-event">
                                                        {label.map(|text| view! { <strong>{text}</strong> })}
                                                        <code>{kind}</code>
                                                    </a>
                                                </td>
                                                <td>{count}</td>
                                            </tr> }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                            <p class="report-status"
                                role="status">
                                {if total == 0 { "沒有符合條件的已提交事件" } else { "查詢完成" }}
                            </p>
                            <nav class="report-actions"
                                aria-label="報表分頁">
                                {first_url.map(|href| view! { <crate::rpt::rpt1001::web_ui::implementation::FirstReportPageLink href/> })}
                                {previous_url.map(|href| view! { <a href=href>"上一頁"</a> })}
                                <span>{format!("第 {page} / {total_pages} 頁 · 共 {total_kinds} 個事件類型")}</span>
                                {next_url.map(|href| view! { <a href=href>"下一頁"</a> })}
                                <form class="report-page-jump"
                                    method="get"
                                    action="/rpt/rpt1001/index">
                                    <input type="hidden"
                                        name="source"
                                        value=source/>
                                    <input type="hidden"
                                        name="event_type"
                                        value=event_type/>
                                    <input type="hidden"
                                        name="page_size"
                                        value=page_size.to_string()/>
                                    {has_range.then(||view!{
                                        <input type="hidden"
                                            name="start"
                                            value=form_start.clone()/>
                                        <input type="hidden"
                                            name="end"
                                            value=form_end.clone()/>
                                    })}
                                    <label for="report-page-number">"前往頁碼"</label>
                                    <input id="report-page-number"
                                        type="number"
                                        name="page"
                                        min="1"
                                        max=total_pages.to_string()
                                        value=page.to_string()
                                        required/>
                                    <button type="submit">"前往"</button>
                                </form>
                            </nav>
                        </section>
                    </details>
                </div>
            </ManagementShell>
        </body>
    </html>
    }
}

pub(crate) fn render_dashboard_unavailable(retry: String) -> String {
    format!(
        "<!doctype html>{}",
        view! {
            <html lang="zh-Hant">
                <head>
                    <meta charset="utf-8"/>
                    <meta name="viewport" content="width=device-width, initial-scale=1"/>
                    <title>"來源分析暫時無法讀取"</title>
                    <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
                    <link rel="stylesheet" href="/assets/source-report.css"/>
                </head>
                <body>
                    <main class="report-unavailable">
                        <section class="report-card" role="alert">
                            <h1>"來源分析暫時無法讀取"</h1>
                            <p>"目前無法取得資料，可用相同條件重試。"</p>
                            <a class="report-export" href=retry>"重試查詢"</a>
                        </section>
                    </main>
                </body>
            </html>
        }
        .to_html()
    )
}

pub(crate) fn render_invalid_date_range(
    retry: String,
    source: String,
    event_type: String,
    page_size: usize,
    start: String,
    end: String,
) -> String {
    use crate::rpt::rpt1001::web_ui::implementation::InvalidDateForm;
    format!(
        "<!doctype html>{}", 
        view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"日期範圍無效"</title>
                <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
                <link rel="stylesheet" href="/assets/source-report.css"/>
            </head>
            <body>
                <main class="report-unavailable">
                    <section class="report-card" role="alert">
                        <h1>"日期範圍無效"</h1>
                        <p>"日期須有效，起日不得晚於迄日；時區為UTC。可直接修正日期，來源、模糊查詢文字及每頁筆數保持。"</p>
                        <InvalidDateForm source event_type page_size start end/>
                        <a class="report-export" href=retry>"清除日期並回到查詢"</a>
                    </section>
                </main>
            </body>
        </html>
    }.to_html())
}

pub fn render_dashboard_filtered(
    source_label: &'static str,
    total: i64,
    source: &str,
    event_type: &str,
) -> String {
    render_dashboard_with_rows(source_label, total, source, event_type, &[])
}

/// 以已提交的 PostgreSQL 彙總資料呈現報表，並保留既有呈現呼叫契約。
pub fn render_dashboard_with_rows(
    source_label: &'static str,
    total: i64,
    source: &str,
    event_type: &str,
    rows: &[EventSummary],
) -> String {
    render_dashboard_with_rows_csrf(source_label, total, source, event_type, rows, "")
}

/// 由已驗證的工作階段提供登出 CSRF，不能由畫面自行產生授權依據。
/// 快照測試使用的呈現函式不負責授權判斷。
pub fn render_dashboard_with_rows_csrf(
    source_label: &'static str,
    total: i64,
    source: &str,
    event_type: &str,
    rows: &[EventSummary],
    logout_csrf: &str,
) -> String {
    // 相容快照明示授權頁；正式路由傳入資料庫計算結果。
    let pages = vec![NavigationPage {
        category_id: "snapshot-member".into(),
        category_name: "會員管理".into(),
        page_id: "snapshot-password".into(),
        page_name: "修改密碼".into(),
        path: "/sso/sso1002/index".into(),
    }];
    render_dashboard_authorized(
        source_label,
        total,
        source,
        event_type,
        rows,
        logout_csrf,
        true,
        true,
        pages,
        true,
    )
}

/// 正式後台只輸出已授權來源的導覽連結；伺服器查詢仍獨立核權。
pub fn render_dashboard_with_rows_csrf_acl(
    source_label: &'static str,
    total: i64,
    source: &str,
    event_type: &str,
    rows: &[EventSummary],
    logout_csrf: &str,
    allow_chat: bool,
    allow_pet: bool,
) -> String {
    render_dashboard_authorized(
        source_label,
        total,
        source,
        event_type,
        rows,
        logout_csrf,
        allow_chat,
        allow_pet,
        Vec::new(),
        true,
    )
}

pub(crate) fn render_dashboard_authorized(
    source_label: &'static str,
    total: i64,
    source: &str,
    event_type: &str,
    rows: &[EventSummary],
    logout_csrf: &str,
    allow_chat: bool,
    allow_pet: bool,
    pages: Vec<NavigationPage>,
    can_export: bool,
) -> String {
    render_dashboard_dictionary(
        source_label,
        total,
        source,
        event_type,
        rows,
        logout_csrf,
        allow_chat,
        allow_pet,
        pages,
        can_export,
        Vec::new(),
        1,
        rows.len().max(1),
    )
}

pub(crate) fn render_dashboard_dictionary(
    source_label: &'static str,
    total: i64,
    source: &str,
    event_type: &str,
    rows: &[EventSummary],
    logout_csrf: &str,
    allow_chat: bool,
    allow_pet: bool,
    pages: Vec<NavigationPage>,
    can_export: bool,
    dictionary: Vec<(String, String, String)>,
    page: usize,
    page_size: usize,
) -> String {
    render_dashboard_with_daily(
        source_label,
        total,
        source,
        event_type,
        rows,
        logout_csrf,
        allow_chat,
        allow_pet,
        pages,
        can_export,
        dictionary,
        page,
        page_size,
        None,
        false,
    )
}

pub(crate) fn render_dashboard_with_daily(
    source_label: &'static str,
    total: i64,
    source: &str,
    event_type: &str,
    rows: &[EventSummary],
    logout_csrf: &str,
    allow_chat: bool,
    allow_pet: bool,
    pages: Vec<NavigationPage>,
    can_export: bool,
    dictionary: Vec<(String, String, String)>,
    page: usize,
    page_size: usize,
    daily: Option<DailyChartView>,
    recent_week: bool,
) -> String {
    let total_kinds = rows.len();
    let PageWindow {
        page,
        page_size,
        total_pages,
        offset,
    } = crate::rpt::rpt1001::api_service::implementation::PageWindow::from_count(
        total_kinds,
        page,
        page_size,
    );
    let rows: Vec<(String, i64)> = rows
        .iter()
        .skip(offset)
        .take(page_size)
        .map(|row| (row.event_type.clone(), row.total))
        .collect();
    format!(
        "<!doctype html>{}",
        view! {
            <DashboardView
                source_label
                total
                source=source.to_string()
                event_type=event_type.to_string()
                rows
                logout_csrf=logout_csrf.to_string()
                allow_chat=allow_chat
                allow_pet=allow_pet
                pages
                can_export
                dictionary
                page
                page_size
                total_kinds
                total_pages
                daily
                recent_week
            />
        }
        .to_html()
    )
}

// 兩參數呼叫仍使用相同的報表呈現契約。
pub fn render_dashboard(source_label: &'static str, total: i64) -> String {
    let source = if source_label == "Pet" {
        "desktop_pet"
    } else {
        "web_chat"
    };
    render_dashboard_filtered(source_label, total, source, "")
}

#[component]
fn ChangePasswordView(
    restricted: bool,
    csrf: String,
    logout_csrf: String,
    pages: Vec<NavigationPage>,
    can_update: bool,
) -> impl IntoView {
    let heading = if restricted {
        "首次登入須更換密碼與Email"
    } else {
        "修改密碼與Email"
    };
    view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"修改密碼"</title>
                <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body><ManagementShell pages logout_csrf>
                <h1>{heading}</h1>
                 {if can_update { view! {  {if can_update { view! { <form method="post" action="/sso/sso1002/rat/update-password">
                    <input type="hidden" name="csrf" value=csrf/>
                    <p>
                        <label for="change-current">"目前密碼"</label>
                        <input id="change-current" type="password" name="current_password"
                            autocomplete="current-password" required maxlength="128"/>
                    </p>
                    <p>
                        <label for="change-new">"新密碼"</label>
                        <input id="change-new" type="password" name="new_password"
                            autocomplete="new-password" required minlength="8" maxlength="128"/>
                    </p>
                    <p>
                        <label for="change-confirm">"確認新密碼"</label>
                        <input id="change-confirm" type="password" name="confirm_password"
                            autocomplete="new-password" required minlength="8" maxlength="128"/>
                    </p>
                    <p>
                       <label for="change-email">"唯一Email"</label>
                        <input id="change-email" type="email" name="email"
                            autocomplete="email" required maxlength="254"/>
                    </p>
                    <button type="submit">"儲存並重新登入"</button>
                </form> }.into_any() } else { view! { <p>"沒有修改密碼 action；請聯絡管理員處理授權。"</p> }.into_any() }}
                <p>"成功後所有裝置都須重新登入。Email不驗證；寄信重設尚未接通。"</p>
                </ManagementShell></body>
        </html>
    }
}

pub fn render_change_password(restricted: bool, csrf: String) -> String {
    render_change_password_with_logout(restricted, csrf, String::new())
}

pub fn render_change_password_with_logout(
    restricted: bool,
    csrf: String,
    logout_csrf: String,
) -> String {
    render_change_password_authorized(restricted, csrf, logout_csrf, Vec::new(), true)
}

pub(crate) fn render_change_password_authorized(
    restricted: bool,
    csrf: String,
    logout_csrf: String,
    pages: Vec<NavigationPage>,
    can_update: bool,
) -> String {
    format!(
        "<!doctype html>{}",
        view! {
            <ChangePasswordView restricted csrf logout_csrf pages can_update/>
        }
        .to_html()
    )
}

#[component]
fn SessionSettingsView(
    seconds: i64,
    csrf: String,
    logout_csrf: String,
    pages: Vec<NavigationPage>,
    can_update: bool,
) -> impl IntoView {
    view! {
        <html lang="zh-Hant">
        <head>
            <meta charset="utf-8"/>
            <meta name="viewport" content="width=device-width, initial-scale=1"/>
            <title>"工作階段設定"</title>
            <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
        </head>
        <body>
            <ManagementShell pages logout_csrf>
                <section aria-labelledby="session-settings-title">
                    <h1 id="session-settings-title">"管理工作階段閒置秒數"</h1>
                    <p>"範圍 60 至 86400 秒；有效登入與續期套用目前設定。"</p>
                    {if can_update {
                        view! { <form method="post" action="/sam/sam1001/update-session-settings">
                            <input type="hidden" name="csrf" value=csrf/>
                            <label for="session-seconds">"閒置秒數"</label>
                            <input id="session-seconds" type="number" name="idle_seconds"
                                min="60" max="86400" required value=seconds/>
                            <button type="submit">"儲存閒置期限"</button>
                        </form> }.into_any()
                    } else {
                        view! { <p>"沒有修改工作階段設定的權限。"</p> }.into_any()
                    }}
                </section>
            </ManagementShell>
        </body>
        </html>
    }
}

pub(crate) fn render_session_settings(
    seconds: i64,
    csrf: String,
    logout_csrf: String,
    pages: Vec<NavigationPage>,
    can_update: bool,
) -> String {
    format!(
        "<!doctype html>{}",
        view! {
            <SessionSettingsView seconds csrf logout_csrf pages can_update/>
        }
        .to_html()
    )
}

#[cfg(test)]
mod results_jump_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;

    #[test]
    fn confirmed_compact_filters_omit_jump_and_keep_query_contract() {
        let html = render_dashboard_filtered("Chat", 0, "web_chat", "chat.message.persisted");
        assert!(!html.contains("跳至查詢結果"));
        assert!(!html.contains("href=\"#report-results-title\""));
        assert!(html.contains("id=\"report-results-title\" tabindex=\"-1\""));
        assert!(!html.contains("aria-label=\"切換報表來源\""));
        assert!(html.contains("for=\"report-start\""));
        assert!(html.contains("for=\"report-end\""));
        assert!(html.contains("清除篩選"));
        assert!(html.contains("action=\"/rpt/rpt1001/index\""));
    }
}

#[cfg(test)]
mod source_switch_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn source_navigation_preserves_exact_utf8_filter_and_escapes_markup() {
        let html = render_dashboard_filtered("Chat", 1, "web_chat", "chat.中文 &");
        assert!(html.contains("name=\"source\""));
        assert!(html.contains("value=\"desktop_pet\""));
        assert!(html.contains("value=\"chat.中文 &amp;\""));
        assert!(html.contains("event_type=chat.%E4%B8%AD%E6%96%87%20%26"));
    }
}

#[cfg(test)]
mod kind_navigation_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn kind_carow_links_to_real_exact_filter_and_escapes_html() {
        let html = render_dashboard_with_rows(
            "Chat",
            1,
            "web_chat",
            "",
            &[EventSummary {
                source_app: "web_chat".into(),
                event_type: "chat.中文 &".into(),
                total: 1,
            }],
        );
        assert!(html.contains("event_type=chat.%E4%B8%AD%E6%96%87%20%26"));
        assert!(html.contains("href="));
        assert!(html.contains("chat.中文 &amp;"));
        assert!(!html.contains("event_type=chat.中文 &"));
    }
}

#[cfg(test)]
mod tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;

    #[test]
    fn active_source_is_marked_for_accessibility() {
        let html = render_dashboard("Pet", 3);
        assert!(html.contains("desktop_pet"));
        assert!(html.contains("for=\"analytics-source\""));
        assert!(html.contains("value=\"desktop_pet\" selected"));
        assert!(html.contains("全部事件類型：3 筆已提交事件"));
    }
}

#[cfg(test)]
mod login_page_is_server_rendered_with_accessible_fields_cases {
    #[test]
    fn login_page_is_server_rendered_with_accessible_fields() {
        let html = crate::sso::sso1001::web_ui::implementation::render_login();
        assert_eq!(html.matches("<!doctype html>").count(), 1);
        assert!(html.contains("action=\"/sso/sso1001/rat/create-session\""));
        assert!(html.contains("name=\"username\""));
        assert!(html.contains("name=\"password\""));
        assert!(html.contains("autocomplete=\"current-password\""));
    }
}

#[cfg(test)]
mod change_form_keeps_wire_names_and_escapes_attribute_values_cases {
    #[test]
    fn change_form_keeps_wire_names_and_escapes_attribute_values() {
        let html = crate::rpt::rpt1001::web_ui::dashboard::render_change_password(
            true,
            "a\" onfocus=\"bad".into(),
        );
        assert_eq!(html.matches("<!doctype html>").count(), 1);
        for name in [
            "current_password",
            "new_password",
            "confirm_password",
            "email",
            "csrf",
        ] {
            assert!(html.contains(&format!("name=\"{name}\"")));
        }
        assert!(html.contains("&quot;"));
        assert!(!html.contains("value=\"a\" onfocus="));
        assert!(html.contains("首次登入須更換密碼與Email"));
        let ordinary = crate::rpt::rpt1001::web_ui::dashboard::render_change_password(
            false,
            "test-csrf".into(),
        );
        assert!(ordinary.contains("修改密碼與Email"));
        assert!(!ordinary.contains("首次登入須更換密碼與Email"));
        assert!(!ordinary.contains("lesson-only-password"));
    }
}

#[cfg(test)]
mod filter_tests {
    #[test]
    fn dashboard_has_accessible_exact_kind_filter_and_escaped_value() {
        let html = crate::rpt::rpt1001::web_ui::dashboard::render_dashboard_filtered(
            "Chat",
            0,
            "web_chat",
            "chat.\" onfocus=\"bad",
        );
        assert_eq!(html.matches("<!doctype html>").count(), 1);
        assert!(html.contains("method=\"get\""));
        assert!(html.contains("action=\"/rpt/rpt1001/index\""));
        assert!(html.contains("name=\"source\""));
        assert!(html.contains("value=\"web_chat\""));
        assert!(html.contains("for=\"event-type\""));
        assert!(html.contains("id=\"event-type\""));
        assert!(html.contains("name=\"event_type\""));
        assert!(html.contains("&quot;"));
        assert!(!html.contains("value=\"chat.\" onfocus="));
        assert!(html.contains("沒有符合條件的已提交事件"));
        assert!(html.contains("/rpt/rpt1001/index?source=web_chat"));
    }
}

#[cfg(test)]
mod summary_caption_tests {
    #[test]
    fn count_label_distinguishes_full_and_exact_kind() {
        assert_eq!(
            crate::rpt::rpt1001::web_service::summary_count_label("Chat", "", 12),
            "Chat 全部事件類型：12 筆已提交事件"
        );
        assert_eq!(
            crate::rpt::rpt1001::web_service::summary_count_label(
                "Chat",
                "chat.message.persisted",
                3
            ),
            "Chat 事件類型「chat.message.persisted」：3 筆已提交事件"
        );
        assert_eq!(
            crate::rpt::rpt1001::web_service::summary_count_label("Pet", "pet.sleep", 0),
            "Pet 事件類型「pet.sleep」：0 筆已提交事件"
        );
    }

    #[test]
    fn real_leptos_ssr_escapes_filtered_type_in_count_label() {
        let html = crate::rpt::rpt1001::web_ui::dashboard::render_dashboard_filtered(
            "Chat",
            3,
            "web_chat",
            "<img src=x onerror=alert(1)>",
        );
        assert!(html.contains("3 筆已提交事件"));
        assert!(html.contains("class=\"summary-count\""));
        assert!(!html.contains("<img src=x onerror=alert(1)>"));
        assert!(html.contains("&lt;img"));
    }
}

#[cfg(test)]
mod csv_filter_ui_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn dashboard_csv_link_encodes_exact_kind_and_escapes_markup() {
        assert_eq!(
            crate::rpt::rpt1001::web_service::encode_query_component("a &中文"),
            "a%20%26%E4%B8%AD%E6%96%87"
        );
        let html = render_dashboard_filtered("Chat", 1, "web_chat", "x&y");
        assert!(html.contains("/rpt/rpt1001/rat/export-summary/web_chat?event_type=x%26y"));
        assert!(!html.contains("event_type=x&y"));
        let empty = render_dashboard_filtered("Chat", 0, "web_chat", "");
        assert!(empty.contains("/rpt/rpt1001/rat/export-summary/web_chat"));
    }
}

#[cfg(test)]
mod event_table_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn committed_kind_rows_are_rendered_in_a_real_leptos_table_and_escaped() {
        let html = render_dashboard_with_rows(
            "Chat",
            3,
            "web_chat",
            "",
            &[
                EventSummary {
                    source_app: "web_chat".into(),
                    event_type: "chat.message.persisted".into(),
                    total: 2,
                },
                EventSummary {
                    source_app: "web_chat".into(),
                    event_type: "<script>bad</script>".into(),
                    total: 1,
                },
            ],
        );
        assert!(html.contains("<table"));
        assert!(html.contains("已提交事件類型明細"));
        assert!(html.contains("chat.message.persisted"));
        assert!(html.contains("&lt;script&gt;bad&lt;/script&gt;"));
        assert!(!html.contains("<script>bad</script>"));
        assert!(html.contains("全部事件類型：3 筆已提交事件"));
    }
}

#[cfg(test)]
mod logout_form_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;

    #[test]
    fn dashboard_includes_logout_form_with_csrf() {
        let html = render_dashboard_with_rows_csrf("Pet", 0, "desktop_pet", "", &[], "logout-hex");
        assert!(html.contains("action=\"/sso/sso1001/rat/delete-session\""));
        assert!(html.contains("name=\"csrf\" value=\"logout-hex\""));
    }
}

#[cfg(test)]
mod logout_csrf_ssr_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn both_leptos_forms_include_distinct_logout_csrf_without_leaking_raw_cookie() {
        let html = render_dashboard_with_rows_csrf("Chat", 0, "web_chat", "", &[], "logout-hex");
        let logout = html
            .split("action=\"/sso/sso1001/rat/delete-session\"")
            .nth(1)
            .unwrap();
        assert!(logout.contains("name=\"csrf\" value=\"logout-hex\""));
        let change =
            render_change_password_with_logout(true, "change-hex".into(), "logout-hex".into());
        assert!(change.contains("name=\"csrf\" value=\"change-hex\""));
        let logout = change
            .split("action=\"/sso/sso1001/rat/delete-session\"")
            .nth(1)
            .unwrap();
        assert!(logout.contains("name=\"csrf\" value=\"logout-hex\""));
    }
}

#[cfg(test)]
mod source_navigation_acl_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;

    #[test]
    fn source_picker_only_shows_authorized_sources() {
        let only_pet = render_dashboard_with_rows_csrf_acl(
            "Pet",
            0,
            "desktop_pet",
            "",
            &[],
            "csrf",
            false,
            true,
        );
        assert!(only_pet.contains("value=\"desktop_pet\""));
        assert!(!only_pet.contains("value=\"web_chat\""));
        assert!(!only_pet.contains("source=web_chat"));
        let only_chat = render_dashboard_with_rows_csrf_acl(
            "Chat",
            0,
            "web_chat",
            "",
            &[],
            "csrf",
            true,
            false,
        );
        assert!(only_chat.contains("value=\"web_chat\""));
        assert!(!only_chat.contains("value=\"desktop_pet\""));
        assert!(!only_chat.contains("source=desktop_pet"));
    }
}

#[cfg(test)]
mod grid_layout_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn real_dashboard_has_semantic_three_row_two_column_shell() {
        let html = render_dashboard_filtered("Chat", 1, "web_chat", "");
        for tag in [
            "<header class=\"analytics-header\"",
            "<aside class=\"analytics-sidebar\"",
            "<main class=\"analytics-content\"",
            "<footer class=\"analytics-footer\"",
        ] {
            assert!(html.contains(tag), "缺少 {tag}");
        }
        assert!(html.contains("grid-template-areas"));
        assert!(
            html.find("<header class=\"analytics-header\"").unwrap()
                < html.find("<aside class=\"analytics-sidebar\"").unwrap()
        );
        assert!(
            html.find("<aside class=\"analytics-sidebar\"").unwrap()
                < html.find("<main class=\"analytics-content\"").unwrap()
        );
        assert!(
            html.find("<main class=\"analytics-content\"").unwrap()
                < html.find("<footer class=\"analytics-footer\"").unwrap()
        );
        assert!(html.contains("action=\"/rpt/rpt1001/index\""));
        assert!(html.contains("已提交事件類型明細"));
    }
}

#[cfg(test)]
mod component_acl_revision_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn ungranted_management_shortcuts_are_absent_before_serialization() {
        let html = render_dashboard_with_rows_csrf_acl(
            "Chat",
            0,
            "web_chat",
            "",
            &[],
            "csrf",
            false,
            false,
        );
        assert!(!html.contains("href=\"/usr/usr1001/index\""));
        assert!(!html.contains("href=\"/sso/sso1002/index\""));
        assert!(!html.contains("source=desktop_pet"));
        assert!(html.contains("analytics-shell"));
    }
    #[test]
    fn password_page_uses_the_same_semantic_shell() {
        let html =
            render_change_password_with_logout(true, "change-token".into(), "logout-token".into());
        for marker in [
            "<header",
            "<aside",
            "analytics-content",
            "<footer",
            "logout-token",
            "change-token",
        ] {
            assert!(html.contains(marker), "缺少 {marker}");
        }
        assert_eq!(html.matches("<html").count(), 1);
        assert_eq!(
            html.matches("action=\"/sso/sso1001/rat/delete-session\"")
                .count(),
            1
        );
    }
    #[test]
    fn protected_rendering_never_patches_serialized_html() {
        for code in [
            include_str!("../../../acl/acl1001/api_router/acl.rs"),
            include_str!("../../../usr/usr1001/api_router/accounts.rs"),
            include_str!("../../../sso/sso1001/api_router/login.rs"),
        ] {
            assert!(!code.contains("replace_range("));
            assert!(!code.contains("page_acl::decorate("));
        }
    }
}

#[cfg(test)]
mod authorized_view_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn grants_and_action_flags_are_applied_by_components() {
        let pages = vec![NavigationPage {
            category_id: "members".into(),
            category_name: "<會員>".into(),
            page_id: "password".into(),
            page_name: "自身密碼".into(),
            path: "/sso/sso1002/index".into(),
        }];
        let html = render_dashboard_authorized(
            "Chat",
            0,
            "web_chat",
            "",
            &[],
            "logout",
            false,
            false,
            pages.clone(),
            false,
        );
        assert!(html.contains("href=\"/sso/sso1002/index\""));
        assert!(html.contains("&lt;會員&gt;"));
        assert!(!html.contains("href=\"/usr/usr1001/index\""));
        assert!(!html.contains("匯出目前篩選 CSV"));
        assert!(!html.contains("data-acl-action"));
        let denied = render_change_password_authorized(
            false,
            "change".into(),
            "logout".into(),
            pages,
            false,
        );
        assert!(!denied.contains("action=\"/sso/sso1002/rat/update-password\""));
        assert!(denied.contains("沒有修改密碼 action"));
        assert!(denied.contains("action=\"/sso/sso1001/rat/delete-session\""));
    }
}
#[cfg(test)]
mod page_jump_tests {
    #[test]
    fn jump_preserves_the_exact_filter_in_escaped_get_fields() {
        let html = crate::rpt::rpt1001::web_ui::dashboard::render_dashboard_filtered(
            "Chat",
            1,
            "web_chat",
            "kind.\"&<",
        );
        assert!(html.contains("report-page-number"));
        assert!(html.contains("action=\"/rpt/rpt1001/index\""));
        assert!(html.contains("name=\"page_size\""));
        assert!(html.contains("name=\"event_type\""));
        assert!(!html.contains("value=\"kind.\"&<\""));
    }
}

#[cfg(test)]
mod report_navigation_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn navigation_preserves_page_size_and_exact_kind_and_targets_results() {
        let rows: Vec<EventSummary> = (0..27)
            .map(|i| EventSummary {
                source_app: "web_chat".into(),
                event_type: if i == 25 {
                    "chat.中文 &".into()
                } else {
                    format!("kind.{i:02}")
                },
                total: 1,
            })
            .collect();
        let html = render_dashboard_dictionary(
            "Chat",
            27,
            "web_chat",
            "",
            &rows,
            "test",
            true,
            false,
            vec![],
            true,
            vec![],
            2,
            25,
        );
        let decoded = html.replace("&amp;", "&");
        assert!(decoded.contains(
            "href=\"/rpt/rpt1001/index?source=web_chat&event_type=&page=1&page_size=25\""
        ));
        assert!(decoded.contains("href=\"/rpt/rpt1001/index?source=web_chat&event_type=chat.%E4%B8%AD%E6%96%87%20%26&page=1&page_size=25\""));
        assert!(decoded.contains("action=\"/rpt/rpt1001/index\""));
        assert!(decoded.contains("第 2 / 2 頁 · 共 27 個事件類型"));
        assert!(!decoded.contains("下一頁"));
        assert!(!html.contains("source=desktop_pet"));
        assert!(html.contains("chat.中文 &amp;"));
        let first = render_dashboard_dictionary(
            "Chat",
            27,
            "web_chat",
            "",
            &rows,
            "test",
            true,
            false,
            vec![],
            true,
            vec![],
            1,
            25,
        )
        .replace("&amp;", "&");
        assert!(first.contains(
            "href=\"/rpt/rpt1001/index?source=web_chat&event_type=&page=2&page_size=25\""
        ));
        assert!(!first.contains("上一頁"));
    }
}

#[cfg(test)]
mod source_shortcut_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn source_select_keeps_filters_and_acl_without_duplicate_shortcuts() {
        let html = render_dashboard_dictionary(
            "Chat",
            0,
            "web_chat",
            "kind.中文 &",
            &[],
            "csrf",
            true,
            true,
            vec![],
            true,
            vec![],
            9,
            50,
        )
        .replace("&amp;", "&");
        assert!(!html.contains("aria-label=\"切換報表來源\""));
        assert!(html.contains("id=\"analytics-source\""));
        assert!(html.contains("value=\"web_chat\""));
        assert!(html.contains("value=\"desktop_pet\""));
        assert!(html.contains("kind.中文 &"));
        assert!(html.contains("name=\"page_size\""));
        assert!(html.contains("value=\"50\""));
        let pet = render_dashboard_dictionary(
            "Pet",
            0,
            "desktop_pet",
            "",
            &[],
            "csrf",
            false,
            true,
            vec![],
            false,
            vec![],
            1,
            10,
        );
        assert!(!pet.contains("source=web_chat"));
        assert!(!pet.contains("匯出目前篩選 CSV"));
    }
}

#[cfg(test)]
mod dictionary_suggestions_tests {
    use crate::rpt::rpt1001::web_ui::dashboard::*;
    #[test]
    fn exact_wire_suggestions_are_escaped_and_do_not_replace_free_text() {
        let html = render_dashboard_dictionary(
            "Chat",
            0,
            "web_chat",
            "未知&原值",
            &[EventSummary {
                source_app: "web_chat".into(),
                event_type: "wire.<&中文".into(),
                total: 1,
            }],
            "csrf",
            true,
            false,
            vec![],
            true,
            vec![
                (
                    "event_type".into(),
                    "wire.<&中文".into(),
                    "事件顯示名".into(),
                ),
                ("source_app".into(), "web_chat".into(), "來源名".into()),
                (
                    "event_type".into(),
                    "other.source.only".into(),
                    "其他來源的類型".into(),
                ),
            ],
            1,
            25,
        );
        assert!(html.contains("list=\"report-event-types\""));
        assert!(html.contains("<datalist"));
        assert!(html.contains("value=\"wire.&lt;&amp;中文\""));
        assert!(html.contains("事件顯示名"));
        assert!(html.contains("未知&amp;原值"));
        assert!(!html.contains("value=\"來源名\""));
        assert!(!html.contains("other.source.only"));
        assert!(!html.contains("其他來源的類型"));
    }
}

#[cfg(test)]
mod all_dates_is_explicit_and_preserves_filter_cases {
    #[test]
    fn all_dates_is_explicit_and_preserves_filter() {
        let html = crate::rpt::rpt1001::web_ui::dashboard::render_dashboard("Chat", 0);
        assert!(html.contains("全部日期"));
    }
}

pub(crate) fn render_source_forbidden() -> String {
    use crate::rpt::rpt1001::web_ui::implementation::SourceForbidden;
    format!("<!doctype html>{}", view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"無法檢視此來源"</title>
                <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
                <link rel="stylesheet" href="/assets/source-report.css"/>
            </head>
            <body><SourceForbidden/></body>
        </html>
    }.to_html())
}

pub(crate) fn render_invalid_pagination(
    source: String,
    event_type: String,
    page: usize,
    page_size: usize,
    start: String,
    end: String,
) -> String {
    use crate::rpt::rpt1001::web_ui::implementation::InvalidPaginationForm;
    format!("<!doctype html>{}", view! {
        <html lang="zh-Hant">
        <head>
            <meta charset="utf-8"/>
            <meta name="viewport" content="width=device-width, initial-scale=1"/>
            <title>"分頁條件無效"</title>
            <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
            <link rel="stylesheet" href="/assets/source-report.css"/>
        </head>
        <body>
            <main class="report-unavailable">
            <section class="report-card" role="alert">
                <h1>"分頁條件無效"</h1>
                <p>"頁碼須從1開始，每頁筆數限10、25或50。無效頁碼已改為1，無效筆數已改為10；請確認條件後重新查詢。"</p>
                <InvalidPaginationForm source event_type page page_size start end/>
            </section>
            </main>
        </body>
        </html>
    }.to_html())
}

#[cfg(test)]
mod refresh_range_tests {
    use super::report_view_url;

    #[test]
    fn recent_week_refresh_is_relative_and_explicit_dates_remain_fixed() {
        let dates = Some(("2026-11-26".into(), "2026-12-03".into()));
        let base = "/rpt/rpt1001/index?source=desktop_pet&event_type=a%26b&page=2&page_size=25";
        assert_eq!(
            report_view_url("desktop_pet", "a&b", 2, 25, &dates, true),
            format!("{base}&range=week"),
        );
        assert_eq!(
            report_view_url("desktop_pet", "a&b", 2, 25, &dates, false),
            format!("{base}&start=2026-11-26&end=2026-12-03"),
        );
    }
}

#[cfg(test)]
mod recent_week_navigation_tests {
    use super::*;

    #[test]
    fn rpt1001_unit_001_clear_and_page_links_keep_the_recent_week_mode() {
        let rows: Vec<_> = (0..21)
            .map(|n| EventSummary {
                source_app: "web_chat".into(),
                event_type: format!("chat.message.{n}"),
                total: 1,
            })
            .collect();
        let html = render_dashboard_with_daily(
            "Chat",
            21,
            "web_chat",
            "chat.message",
            &rows,
            "",
            true,
            false,
            Vec::new(),
            true,
            Vec::new(),
            1,
            20,
            Some(DailyChartView {
                requested_start: None,
                requested_end: None,
                start: "2026-11-28".into(),
                end: "2026-12-04".into(),
                points: Vec::new(),
                unknown_dates: 0,
            }),
            true,
        );
        assert!(html.contains("range=week"));
        for label in ["清除篩選", "下一頁"] {
            let prefix = html.split(label).next().unwrap();
            let href = prefix
                .rsplit_once("href=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap();
            assert!(href.contains("range=week"), "{label}: {href}");
        }
    }
}
