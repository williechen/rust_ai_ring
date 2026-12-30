use super::login_hydrate::LoginBody;
use leptos::prelude::*;

#[component]
fn LoginView(username: String, message: String, next: String) -> impl IntoView {
    let options = leptos_config::LeptosOptions::builder()
        .output_name("rust_ai_analytics")
        .build();
    view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <title>"Analytics 帳密登入"</title>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <HydrationScripts options/>
                <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body>
                <LoginBody username message next/>
            </body>
        </html>
    }
}

pub fn render_login() -> String {
    render_login_result("", "")
}

pub fn render_login_result(username: &str, message: &str) -> String {
    render_login_with_next(username, message, "")
}

pub(crate) fn render_login_with_next(username: &str, message: &str, next: &str) -> String {
    let next = crate::common::application::return_target::checked(next).unwrap_or("");
    format!("<!doctype html>{}",view!{<LoginView username=username.to_owned() message=message.to_owned() next=next.to_owned()/>}.to_html())
}

/// 改密前的登入已過期或不存在時，提供回登入的站內入口。
pub(crate) fn render_password_login_required() -> String {
    let page = view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"請重新登入"</title>
                <style data-project-style="analytics">{include_str!("../../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body>
                <main class="analytics-auth">
                    <h1>"請重新登入"</h1>
                    <p>"登入已失效，請重新登入後再修改密碼。"</p>
                    <a href="/sso/sso1001/index">"回登入頁"</a>
                </main>
            </body>
        </html>
    };
    format!("<!doctype html>{}", page.to_html())
}

#[cfg(test)]
mod tests {
    #[test]
    fn sso1001_unit_002() {
        let page = super::render_login_with_next("admin", "登入失敗", "/rpt/rpt1001/index");
        assert!(page.contains("rust_ai_analytics"));
        assert!(page.contains("pkg/rust_ai_analytics.js"));
        assert!(page.contains("id=\"analytics-login-next\""));
        assert!(page.contains("value=\"/rpt/rpt1001/index\""));
        assert!(page.contains("id=\"analytics-password\""));
        assert!(page.contains("顯示密碼"));
    }
}
