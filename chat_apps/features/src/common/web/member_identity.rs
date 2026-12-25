use async_trait::async_trait;
use axum::http::HeaderMap;

use crate::common::member_access::AccessError;

/// 多個功能入口使用的會員請求身分契約；SSO2001 實作由組裝入口注入。
#[async_trait]
pub trait MemberIdentity: Send + Sync {
    /// 從現行請求辨識有效會員；缺少或失效的憑證回傳 Unauthorized。
    async fn active_member(&self, headers: &HeaderMap) -> Result<String, AccessError>;
}
