use crate::common::domain::ChatMessage;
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
}
