//! SSO1002 管理端本人密碼與 Email 修改畫面。
use crate::common::web::management::ManagementShell;
use crate::common::web::navigation::NavigationPage;
use leptos::prelude::*;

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
                <style data-project-style="analytics">{include_str!("../../../assets/server/css/dashboard.css")}</style>
            </head>
            <body><ManagementShell pages logout_csrf>
                <h1>{heading}</h1>
                 {if can_update { view! { <form method="post" action="/sso/sso1002/rat/update-password">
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

/// 測試用：不帶登出 CSRF 的改密頁。
#[cfg(test)]
pub fn render_change_password(restricted: bool, csrf: String) -> String {
    render_change_password_with_logout(restricted, csrf, String::new())
}

/// 測試用：帶登出 CSRF、預設可修改的改密頁。
#[cfg(test)]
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
