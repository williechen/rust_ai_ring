//! 會員相關頁面共用的文件外框。
use leptos::prelude::*;

/// 提供標題、樣式與主要區塊；表單內容由各功能自行決定。
#[component]
pub(crate) fn MemberDocument(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <html lang="zh-Hant">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>{title}</title>
                <style data-project-style="chat">{include_str!("../../../assets/ui/css/chat.css")}</style>
            </head>
            <body>
                <main class="account-workspace">
                    <h1>{title}</h1>
                    {children()}
                </main>
            </body>
        </html>
    }
}
