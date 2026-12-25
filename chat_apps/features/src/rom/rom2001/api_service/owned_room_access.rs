use async_trait::async_trait;
use axum::http::HeaderMap;

/// 會員存取介面的拒絕或資料來源失敗。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessError {
    Unauthorized,
    Unavailable,
}

/// ROM2001 頁面與守衛依賴的會員身分契約；實作由組裝入口注入。
#[async_trait]
pub trait MemberIdentity: Send + Sync {
    /// 從現行請求辨識有效會員；缺少或失效的憑證回傳 Unauthorized。
    async fn active_member(&self, headers: &HeaderMap) -> Result<String, AccessError>;
}

/// 由 MBR2002 判定會員是否須先完成首次密碼修改。
#[async_trait]
pub trait PasswordStatus: Send + Sync {
    /// 讀取指定會員目前的首次改密狀態；查詢失敗回傳 Unavailable。
    async fn requires_change(&self, member: &str) -> Result<bool, AccessError>;
}
