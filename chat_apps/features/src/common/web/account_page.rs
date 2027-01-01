//! 本人入口頁的跨功能呈現介面。
use async_trait::async_trait;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Html;

/// 本人入口頁內建房表單的草稿與結果。
pub struct AccountDraft {
    pub message: String,
    pub name: String,
    pub room_id: Option<String>,
    pub category: String,
}

/// 由 MBR2002 實作；ROM2001 建房後以同一頁面呈現結果。
#[async_trait]
pub trait AccountPage: Send + Sync {
    /// 呈現頁面，並依本人權限調整可用操作。
    async fn page(
        &self,
        headers: &HeaderMap,
        draft: AccountDraft,
    ) -> Result<Html<String>, StatusCode>;

    /// 輸入有誤時只呈現保留草稿的建房表單，不附加其他操作。
    async fn draft_page(
        &self,
        headers: &HeaderMap,
        draft: AccountDraft,
    ) -> Result<Html<String>, StatusCode>;
}
