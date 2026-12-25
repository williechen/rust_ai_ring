use async_trait::async_trait;

/// 會員存取介面的拒絕或資料來源失敗。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessError {
    Unauthorized,
    Unavailable,
}

/// 由 MBR2002 判定會員是否須先完成首次密碼修改。
#[async_trait]
pub trait PasswordStatus: Send + Sync {
    /// 讀取指定會員目前的首次改密狀態；查詢失敗回傳 Unavailable。
    async fn requires_change(&self, member: &str) -> Result<bool, AccessError>;
}
