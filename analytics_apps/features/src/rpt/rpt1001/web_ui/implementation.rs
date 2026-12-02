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
