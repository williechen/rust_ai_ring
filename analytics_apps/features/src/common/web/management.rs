use crate::sam::sam1001::web_ui::navigation::Navigation;
use crate::sam::sam1001::web_ui::navigation::NavigationPage;
use leptos::prelude::*;

/// 呈現正式處理器提供的權限資料；元件本身不查詢資料庫。
#[component]
pub(crate) fn ManagementShell(
    pages: Vec<NavigationPage>,
    logout_csrf: String,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="analytics-shell">
            <header class="analytics-header">
                <h1>"Analytics 管理後台"</h1>
            </header>
            <aside class="analytics-sidebar">
                <details open>
                    <summary>"功能導覽"</summary>
                    <Navigation pages/>
                </details>
            </aside>
            <main class="analytics-content">{children()}</main>
            <footer class="analytics-footer">
                <p>"來源查詢由伺服器依角色及授權範圍檢查。"</p>
                <form method="post" action="/sso/sso1001/rat/delete-session">
                    <input type="hidden" name="csrf" value=logout_csrf/>
                    <button type="submit">"登出"</button>
                </form>
            </footer>
        </div>
    }
}
