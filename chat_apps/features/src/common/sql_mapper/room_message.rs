use crate::common::domain::ChatMessage;
use crate::common::domain::Room;
use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error("房間存取錯誤: {0}")]
    RoomAccessError(String),
    #[error("訊息存取錯誤: {0}")]
    MessageAccessError(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomCategory {
    pub code: String,
    pub label: String,
}

#[async_trait]
/// 房間資料存取介面，隔離目錄查詢與房間持久化的具體資料庫實作。
///
/// 分類查詢未接通時必須回傳明確錯誤，不能默認成未篩選列表。
pub trait RoomRepository: Send + Sync {
    async fn categories(&self) -> Result<Vec<RoomCategory>, RepositoryError> {
        Err(
            crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(
                "分類目錄未接通".into(),
            ),
        )
    }
    async fn directory(&self, query: &str, category: &str) -> Result<Vec<Room>, RepositoryError> {
        if !category.is_empty() {
            return Err(
                crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(
                    "分類查詢未接通".into(),
                ),
            );
        }
        if query.is_empty() {
            self.list().await
        } else {
            self.search_by_name(query).await
        }
    }
    async fn find_by_id(&self, room_id: &str) -> Result<Option<Room>, RepositoryError>;

    async fn create(&self, room: &Room) -> Result<(), RepositoryError>;

    async fn list(&self) -> Result<Vec<Room>, RepositoryError>;

    async fn search_by_name(&self, query: &str) -> Result<Vec<Room>, RepositoryError>;
}

#[async_trait]
pub trait MessageRepository: Send + Sync {
    async fn list_by_room(&self, room_id: &str) -> Result<Vec<ChatMessage>, RepositoryError>;
    async fn create(&self, message: &ChatMessage) -> Result<(), RepositoryError>;
}

/// 寫入前須在同一交易重驗目前的會員、房間及 Session。
#[cfg(not(target_arch = "wasm32"))]
pub(crate) trait AuthorizedMessageWriter {
    type Error;

    fn persist(
        &self,
        message: &ChatMessage,
    ) -> impl std::future::Future<Output = Result<bool, Self::Error>> + Send;
}
