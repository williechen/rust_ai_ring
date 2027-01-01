//! SAM1001 管理工作階段閒置政策設定畫面。
use crate::common::web::management::ManagementShell;
use crate::common::web::navigation::NavigationPage;
use leptos::prelude::*;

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
                        view! { <form method="post" action="/sam/sam1001/rat/update-session-settings">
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
