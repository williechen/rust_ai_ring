use async_trait::async_trait;
use sqlx::SqliteConnection;

/// ROM2001 建房交易使用的會員 Session 查核介面。
#[async_trait]
pub trait CreateRoomSession: Send + Sync {
    /// 在指定 SQLite 連線以 DB 時間驗有效會員 Session。
    async fn active_member(
        &self,
        connection: &mut SqliteConnection,
        digest: &str,
    ) -> Result<Option<String>, sqlx::Error>;
}

/// ROM2001 建房交易使用的首次改密查核介面。
#[async_trait]
pub trait CreateRoomPassword: Send + Sync {
    /// 在指定 SQLite 連線查核首次改密狀態。
    async fn requires_change(
        &self,
        connection: &mut SqliteConnection,
        member: &str,
    ) -> Result<bool, sqlx::Error>;
}

/// ROM2001 建房交易使用的會員 Action 查核介面。
#[async_trait]
pub trait CreateRoomAction: Send + Sync {
    /// 在指定 SQLite 連線查核固定建房 Action 與個人 deny。
    async fn allowed(
        &self,
        connection: &mut SqliteConnection,
        member: &str,
        action: &str,
    ) -> Result<bool, sqlx::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 建房儲存邊界回傳的授權、分類與資料庫錯誤。
pub enum CreateRoomFailure {
    Unauthorized,
    Forbidden,
    UnknownCategory,
    Conflict,
    Unavailable,
}
