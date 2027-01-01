//! MBR2001 會員註冊頁面。
use crate::common::ui::member_document::MemberDocument;
use leptos::prelude::*;

/// 呈現空白註冊表單或註冊完成頁。
pub fn render_signup(complete: bool) -> String {
    render_signup_page(complete, String::new(), String::new(), String::new(), None)
}

/// 帳號或 Email 重複時保留輸入並顯示原因；不回填密碼。
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn render_signup_conflict(
    username: String,
    email: String,
    display_name: String,
) -> String {
    render_signup_page(
        false,
        username,
        email,
        display_name,
        Some("帳號或 Email 已被使用，請修改後再送出。"),
    )
}

fn render_signup_page(
    complete: bool,
    username: String,
    email: String,
    display_name: String,
    error: Option<&'static str>,
) -> String {
    let title = if complete {
        "註冊完成"
    } else {
        "會員註冊"
    };
    format!(
        "<!doctype html>{}",
        view! {
        <MemberDocument title>
        {if complete {
            view! {
                <p>"目前保持登出，請回首頁重新選擇聊天室，再登入。"</p>
                <a href="/rdi/rdi2001/index">"回首頁"</a>
            }.into_any()
        } else {
            view! {
                {error.map(|message| view! { <p role="alert">{message}</p> })}
                <form class="account-form" method="post" action="/mbr/mbr2001/rat/create-member">
                    <label for="signup-username">"帳號"</label>
                    <input id="signup-username"
                        name="username"
                        value=username
                        required
                        minlength="3"
                        maxlength="32"
                        autocomplete="username"/>
                    <label for="signup-email">"Email"</label>
                    <input id="signup-email"
                        name="email"
                        value=email
                        type="email"
                        required
                        maxlength="254"
                        autocomplete="email"/>
                    <label for="signup-name">"顯示名稱"</label>
                    <input id="signup-name"
                        name="display_name"
                        value=display_name
                        required
                        maxlength="32"/>
                    <label for="signup-password">"密碼"</label>
                    <input id="signup-password"
                        name="password"
                        type="password"
                        required
                        minlength="8"
                        maxlength="128"
                        autocomplete="new-password"/>
                    <button type="submit">"建立會員"</button>
                 </form><a href="/sso/sso2001/index">"回登入頁"</a>
            }.into_any()
        }}
        </MemberDocument>}
        .to_html()
    )
}
