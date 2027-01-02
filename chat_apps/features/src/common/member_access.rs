//! 會員身分、首次改密與操作權限的跨功能介面；實作由組裝入口注入。
use async_trait::async_trait;
use sqlx::{SqliteConnection, SqlitePool};
use std::sync::Arc;

/// 會員建立聊天室的操作代碼。
pub const CREATE_ROOM_ACTION: &str = "member-room-create";
/// 會員修改本人密碼的操作代碼；首次改密前只允許這項操作。
pub const PASSWORD_ACTION: &str = "member-password-update";

/// 會員存取介面的拒絕或資料來源失敗。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessError {
    Unauthorized,
    Forbidden,
    Unavailable,
}

impl AccessError {
    /// 映射為 HTTP 狀態：未授權 401，權限不足 403，資料來源失敗 503。
    pub fn http_status(self) -> axum::http::StatusCode {
        match self {
            Self::Unauthorized => axum::http::StatusCode::UNAUTHORIZED,
            Self::Forbidden => axum::http::StatusCode::FORBIDDEN,
            Self::Unavailable => axum::http::StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

/// 由 MBR2002 判定會員是否須先完成首次密碼修改。
#[async_trait]
pub trait PasswordStatus: Send + Sync {
    /// 讀取指定會員目前的首次改密狀態；查詢失敗回傳 Unavailable。
    async fn requires_change(&self, member: &str) -> Result<bool, AccessError>;
}

/// 進房、歷史與即時連線共用的會員身分及首次改密介面。
#[derive(Clone)]
pub struct MemberAccessState {
    pub identity: Arc<dyn crate::common::web::member_identity::MemberIdentity>,
    pub password: Arc<dyn PasswordStatus>,
}

/// 由 SSO2001 實作，在呼叫端的連線或交易內查核會員 Session。
#[async_trait]
pub trait SessionCheck: Send + Sync {
    /// 以資料庫時間及憑證摘要取得仍有效的會員 ID。
    async fn active_member(
        &self,
        connection: &mut SqliteConnection,
        digest: &str,
    ) -> Result<Option<String>, sqlx::Error>;
}

/// 由 MBR2002 實作，在呼叫端的連線或交易內查核首次改密狀態。
#[async_trait]
pub trait PasswordCheck: Send + Sync {
    /// 會員是否仍須完成首次密碼修改。
    async fn requires_change(
        &self,
        connection: &mut SqliteConnection,
        member: &str,
    ) -> Result<bool, sqlx::Error>;
}

/// 由 MBR2002 實作，在呼叫端的連線或交易內查核會員操作權限。
#[async_trait]
pub trait ActionCheck: Send + Sync {
    /// 依角色授權與個人例外判定；個人拒絕優先。
    async fn allowed(
        &self,
        connection: &mut SqliteConnection,
        member: &str,
        action: &str,
    ) -> Result<bool, sqlx::Error>;
}

/// 會員變更操作共用的完整核對；寫入前須在同一交易內再核對一次。
#[derive(Clone)]
pub struct MemberChecks {
    pub sessions: Arc<dyn SessionCheck>,
    pub passwords: Arc<dyn PasswordCheck>,
    pub actions: Arc<dyn ActionCheck>,
}

impl MemberChecks {
    /// 依序核對 Session、首次改密與操作權限，回傳會員 ID。
    pub async fn authorize(
        &self,
        connection: &mut SqliteConnection,
        digest: &str,
        action: &str,
    ) -> Result<String, AccessError> {
        let unavailable = |_| AccessError::Unavailable;
        let member = self
            .sessions
            .active_member(connection, digest)
            .await
            .map_err(unavailable)?
            .ok_or(AccessError::Unauthorized)?;
        if action != PASSWORD_ACTION
            && self
                .passwords
                .requires_change(connection, &member)
                .await
                .map_err(unavailable)?
        {
            return Err(AccessError::Forbidden);
        }
        if !self
            .actions
            .allowed(connection, &member, action)
            .await
            .map_err(unavailable)?
        {
            return Err(AccessError::Forbidden);
        }
        Ok(member)
    }

    /// 以連線池的單一連線預先核對；核對後立即歸還連線。
    pub async fn authorize_on(
        &self,
        pool: &SqlitePool,
        digest: &str,
        action: &str,
    ) -> Result<String, AccessError> {
        let mut connection = pool.acquire().await.map_err(|_| AccessError::Unavailable)?;
        self.authorize(&mut connection, digest, action).await
    }
}
