use crate::common::domain::ChatMessage;
use crate::common::domain::MessageAuthor;
use crate::common::domain::Room;
use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RepositoryError;
use crate::common::sql_mapper::room_message::RoomRepository;
use uuid::Uuid;
#[derive(Debug, Clone, Default)]
pub struct ChatService;

impl ChatService {
    pub fn new() -> Self {
        Self
    }

    /// 使用已驗證的會員身分建立訊息作者，不接受訊息內容自行指定作者。
    pub fn send_member_message(
        &self,
        room_id: String,
        content: String,
        member_id: String,
    ) -> ChatMessage {
        ChatMessage {
            id: Uuid::new_v4().to_string(),
            room_id,
            author: crate::common::domain::MessageAuthor::User { user_id: member_id },
            content,
        }
    }

    pub fn send_message(&self, room_id: String, content: String) -> ChatMessage {
        ChatMessage {
            id: Uuid::new_v4().to_string(),
            room_id,
            author: crate::common::domain::MessageAuthor::AnonymousUser,
            content,
        }
    }
}

/// 只有資料庫建立成功後才通知訂閱者，寫入失敗時不執行通知閉包。

pub async fn persist_then_publish(
    repository: &dyn MessageRepository,
    message: ChatMessage,
    publish: impl FnOnce(ChatMessage),
) -> Result<(), RepositoryError> {
    repository.create(&message).await?;
    publish(message);
    Ok(())
}

/// 確認查到的房間 ID 與訊息目標一致，才進行寫入及通知。

pub async fn persist_in_existing_room(
    rooms: &dyn RoomRepository,
    messages: &dyn MessageRepository,
    message: ChatMessage,
    publish: impl FnOnce(ChatMessage),
) -> Result<(), RepositoryError> {
    match rooms.find_by_id(&message.room_id).await? {
        Some(room) if room.id == message.room_id => {
            persist_then_publish(messages, message, publish).await
        }
        Some(_) => Err(
            crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(
                "房間 ID 不一致".into(),
            ),
        ),
        None => Err(
            crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(
                "房間不存在".into(),
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use crate::msg::msg2001::api_service::catalog::*;
    use async_trait::async_trait;

    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    use std::sync::atomic::Ordering;
    struct FailingRepository;
    #[async_trait]
    impl MessageRepository for FailingRepository {
        async fn list_by_room(&self, _: &str) -> Result<Vec<ChatMessage>, RepositoryError> {
            Err(
                crate::common::sql_mapper::room_message::RepositoryError::MessageAccessError(
                    "DB unavailable".into(),
                ),
            )
        }
        async fn create(&self, _: &ChatMessage) -> Result<(), RepositoryError> {
            Err(
                crate::common::sql_mapper::room_message::RepositoryError::MessageAccessError(
                    "DB unavailable".into(),
                ),
            )
        }
    }

    struct SuccessfulRepository;
    #[async_trait]
    impl MessageRepository for SuccessfulRepository {
        async fn list_by_room(&self, _: &str) -> Result<Vec<ChatMessage>, RepositoryError> {
            Ok(Vec::new())
        }
        async fn create(&self, _: &ChatMessage) -> Result<(), RepositoryError> {
            Ok(())
        }
    }

    struct ExistingRoom;
    #[async_trait]
    impl RoomRepository for ExistingRoom {
        async fn find_by_id(&self, id: &str) -> Result<Option<Room>, RepositoryError> {
            Ok(Some(Room {
                id: id.into(),
                category_room_id: "c1".into(),
                category_label: None,
                name: "room".into(),
            }))
        }
        async fn create(&self, _: &Room) -> Result<(), RepositoryError> {
            Ok(())
        }
        async fn list(&self) -> Result<Vec<Room>, RepositoryError> {
            Ok(Vec::new())
        }
        async fn search_by_name(&self, _: &str) -> Result<Vec<Room>, RepositoryError> {
            Ok(Vec::new())
        }
    }

    struct MissingRoom;
    #[async_trait]
    impl RoomRepository for MissingRoom {
        async fn find_by_id(&self, _: &str) -> Result<Option<Room>, RepositoryError> {
            Ok(None)
        }
        async fn create(&self, _: &Room) -> Result<(), RepositoryError> {
            Ok(())
        }
        async fn list(&self) -> Result<Vec<Room>, RepositoryError> {
            Ok(Vec::new())
        }
        async fn search_by_name(&self, _: &str) -> Result<Vec<Room>, RepositoryError> {
            Ok(Vec::new())
        }
    }

    struct WrongRoom;
    #[async_trait]
    impl RoomRepository for WrongRoom {
        async fn find_by_id(&self, _: &str) -> Result<Option<Room>, RepositoryError> {
            Ok(Some(Room {
                id: "another-room".into(),
                category_room_id: "category".into(),
                category_label: None,
                name: "其他房間".into(),
            }))
        }
        async fn create(&self, _: &Room) -> Result<(), RepositoryError> {
            Ok(())
        }
        async fn list(&self) -> Result<Vec<Room>, RepositoryError> {
            Ok(Vec::new())
        }
        async fn search_by_name(&self, _: &str) -> Result<Vec<Room>, RepositoryError> {
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn failed_write_never_publishes() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let message = ChatMessage {
            id: "m-1".into(),
            room_id: "r-1".into(),
            author: crate::common::domain::MessageAuthor::AnonymousUser,
            content: "hello".into(),
        };
        let result = persist_then_publish(&FailingRepository, message, move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        })
        .await;
        assert!(result.is_err());
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn successful_write_publishes_exactly_once() {
        let publishes = Arc::new(AtomicUsize::new(0));
        let observed = publishes.clone();
        let message = ChatMessage {
            id: "m-success".into(),
            room_id: "r-success".into(),
            author: crate::common::domain::MessageAuthor::AnonymousUser,
            content: "hello".into(),
        };

        persist_then_publish(&SuccessfulRepository, message, move |published| {
            assert_eq!(published.id, "m-success");
            observed.fetch_add(1, Ordering::SeqCst);
        })
        .await
        .expect("successful storage must allow publish");

        assert_eq!(publishes.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn missing_room_blocks_message_and_publish() {
        let mut calls = 0;
        let msg = ChatMessage {
            id: "m".into(),
            room_id: "absent".into(),
            author: crate::common::domain::MessageAuthor::AnonymousUser,
            content: "hi".into(),
        };
        let result =
            persist_in_existing_room(&MissingRoom, &SuccessfulRepository, msg, |_| calls += 1)
                .await;
        assert!(matches!(result, Err(RepositoryError::RoomAccessError(_))));
        assert_eq!(calls, 0);
    }

    #[tokio::test]
    async fn existing_room_allows_persist_and_publish() {
        let mut calls = 0;
        let msg = ChatMessage {
            id: "m".into(),
            room_id: "r1".into(),
            author: crate::common::domain::MessageAuthor::AnonymousUser,
            content: "hi".into(),
        };
        persist_in_existing_room(&ExistingRoom, &SuccessfulRepository, msg, |_| calls += 1)
            .await
            .unwrap();
        assert_eq!(calls, 1);
    }

    #[tokio::test]
    async fn mismatched_room_id_must_not_persist_or_publish() {
        let mut published = 0;
        let message = ChatMessage {
            id: "message-1".into(),
            room_id: "requested-room".into(),
            author: crate::common::domain::MessageAuthor::AnonymousUser,
            content: "hello".into(),
        };
        let result = persist_in_existing_room(&WrongRoom, &SuccessfulRepository, message, |_| {
            published += 1
        })
        .await;
        assert!(matches!(result, Err(RepositoryError::RoomAccessError(_))));
        assert_eq!(published, 0);
    }
}
