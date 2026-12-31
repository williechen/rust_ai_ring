use crate::rdi::rdi2001::web_ui::missing::MissingPage;
use axum::{
    http::{StatusCode, Uri, header},
    response::{Html, IntoResponse, Response},
};
use leptos::prelude::*;

/// 處理未命中路由的請求，讓網頁保留返回目錄的恢復入口。
///
/// # 輸入與回傳
/// 只讀取請求路徑；未知 API 或 WebSocket 路徑回傳空白 404，
/// 其他路徑回傳含恢復畫面的 404，並禁止快取。
///
/// # 限制
/// 不回顯查詢字串、不自動重新導向，也不將機器介面錯誤轉成成功網頁。
pub(crate) async fn missing_page(uri: Uri) -> Response {
    let path = uri.path();
    if path.split('/').nth(3) == Some("rat")
        || path == "/api"
        || path.starts_with("/api/")
        || path == "/ws"
        || path.starts_with("/ws/")
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let html = format!(
        "<!doctype html>{}",
        view! {
            <html lang="zh-Hant"><head><meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"找不到頁面"</title>
                <style>{include_str!("../../../../assets/ui/css/chat.css")}</style>
            </head><body><main class="app"><MissingPage/></main></body></html>
        }
        .to_html()
    );
    (
        StatusCode::NOT_FOUND,
        [(header::CACHE_CONTROL, "no-store")],
        Html(html),
    )
        .into_response()
}
