pub mod input;

use crate::evi::evi1001::sql_mapper::{EventWriteError, EventWriter, PersistOutcome};

#[derive(Clone)]
pub struct IngestTokens {
    pub chat: String,
    pub pet: String,
}

impl IngestTokens {
    /// 建立兩個各自獨立的接收憑證，設定有誤時只回傳通用錯誤。
    pub fn new(chat: String, pet: String) -> Result<Self, &'static str> {
        if chat.is_empty() || pet.is_empty() || chat == pet || chat.len() > 512 || pet.len() > 512 {
            return Err("來源憑證設定不合法");
        }
        Ok(Self { chat, pet })
    }

    pub(crate) fn authorized(&self, source: &str, header: &str) -> bool {
        let token = match source {
            "web_chat" => &self.chat,
            "desktop_pet" => &self.pet,
            _ => return false,
        };
        // 不接受空憑證；固定長度逐位比較避免提早依內容退出。
        if token.is_empty() || token.len() > 512 {
            return false;
        }
        let expected = format!("Bearer {token}");
        let a = expected.as_bytes();
        let b = header.as_bytes();
        let mut diff = a.len() ^ b.len();
        for i in 0..a.len().max(b.len()) {
            diff |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
        }
        diff == 0
    }
}

pub(crate) enum IngestError {
    Invalid,
    Unauthorized,
    Unavailable,
}

pub(crate) async fn receive(
    writer: &impl EventWriter,
    tokens: &IngestTokens,
    authorization: &str,
    event: &crate::evi::evi1001::api_dto::EventInput,
) -> Result<PersistOutcome, IngestError> {
    if !input::valid_event(event) {
        return Err(IngestError::Invalid);
    }
    if !tokens.authorized(&event.source_app, authorization) {
        return Err(IngestError::Unauthorized);
    }
    writer.write(event).await.map_err(|error| match error {
        EventWriteError::Invalid => IngestError::Invalid,
        EventWriteError::Unavailable => IngestError::Unavailable,
    })
}

#[cfg(test)]
mod tests {
    use super::IngestTokens;

    #[test]
    fn token_must_match_the_claimed_source() {
        let tokens = IngestTokens {
            chat: "chat-secret".into(),
            pet: "pet-secret".into(),
        };
        assert!(tokens.authorized("web_chat", "Bearer chat-secret"));
        assert!(tokens.authorized("desktop_pet", "Bearer pet-secret"));
        assert!(!tokens.authorized("desktop_pet", "Bearer chat-secret"));
        assert!(!tokens.authorized("web_chat", "Bearer "));
        assert!(!tokens.authorized("web_chat", "chat-secret"));
    }
}
