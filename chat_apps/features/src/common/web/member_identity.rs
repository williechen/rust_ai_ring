use async_trait::async_trait;
use axum::http::HeaderMap;

use crate::common::member_access::AccessError;

/// 多個功能入口使用的會員請求身分契約；SSO2001 實作由組裝入口注入。
#[async_trait]
pub trait MemberIdentity: Send + Sync {
    /// 從現行請求辨識有效會員；缺少或失效的憑證回傳 Unauthorized。
    async fn active_member(&self, headers: &HeaderMap) -> Result<String, AccessError>;

    /// 從可信 Cookie 取得訊息交易重驗使用的 Session 摘要。
    fn session_digest(&self, headers: &HeaderMap) -> Result<String, AccessError>;
}
