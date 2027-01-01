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

    /// 沒有 Chat Cookie 時回傳 None；重複或畸形的 Cookie 回傳 Unauthorized。
    fn optional_session_digest(&self, headers: &HeaderMap) -> Result<Option<String>, AccessError>;

    /// 依操作用途衍生綁定目前 Session 的 CSRF 值。
    fn csrf(&self, headers: &HeaderMap, purpose: &str) -> Result<String, AccessError>;

    /// 僅在 Session 仍有效時延長期限，回傳要寫回的 Set-Cookie 值。
    async fn renew_cookie(&self, headers: &HeaderMap) -> Result<String, AccessError>;

    /// 在呼叫端的 SQLite 交易內撤銷指定摘要的 Session，與資料變更一起提交。
    async fn revoke_in(
        &self,
        connection: &mut sqlx::SqliteConnection,
        digest: &str,
    ) -> Result<(), AccessError>;

    /// 在改密交易內撤銷該會員的所有 Session 與登入等待狀態。
    async fn revoke_all_in(
        &self,
        connection: &mut sqlx::SqliteConnection,
        member: &str,
    ) -> Result<(), AccessError>;
}
