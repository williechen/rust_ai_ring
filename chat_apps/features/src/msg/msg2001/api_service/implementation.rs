use crate::common::domain::ChatMessage;
use crate::common::domain::Room;
use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RepositoryError;
use crate::common::sql_mapper::room_message::RoomRepository;

#[derive(Debug)]
pub enum HistoryError {
    Invalid,
    Missing,
    Store(RepositoryError),
}

pub async fn read(
    rooms: &dyn RoomRepository,
    messages: &dyn MessageRepository,
    id: &str,
) -> Result<Vec<ChatMessage>, HistoryError> {
    validate_id(id)?;
    let room = rooms.find_by_id(id).await.map_err(HistoryError::Store)?;
    if !room.is_some_and(|r| r.id == id) {
        return Err(HistoryError::Missing);
    }
    messages.list_by_room(id).await.map_err(HistoryError::Store)
}

/// 以相同識別規則處理歷史 HTTP 請求與其他呼叫者。
pub fn validate_id(id: &str) -> Result<(), HistoryError> {
    if id.trim().is_empty() || id.len() > 40 || id.contains('\0') {
        Err(HistoryError::Invalid)
    } else {
        Ok(())
    }
}

/// 每次授權都使用既有儲存介面讀取目前房間，不沿用握手快照。
pub async fn exists(rooms: &dyn RoomRepository, room_id: &str) -> Result<bool, RepositoryError> {
    Ok(rooms
        .find_by_id(room_id)
        .await?
        .is_some_and(|room| room.id == room_id))
}

pub trait MemberNames: Sync {
    fn names(
        &self,
        ids: Vec<String>,
    ) -> impl std::future::Future<Output = Result<Vec<String>, String>> + Send;
}

pub async fn online_names(
    store: &impl MemberNames,
    ids: Vec<String>,
) -> Result<Vec<String>, String> {
    let mut names = store.names(ids).await?;
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod validation_tests {
    #[test]
    fn historical_ids_stay_supported() {
        for id in ["r", "historical-room"] {
            assert!(crate::msg::msg2001::api_service::implementation::validate_id(id).is_ok());
        }
        for id in ["", " ", "a\0b", &"a".repeat(41)] {
            assert!(crate::msg::msg2001::api_service::implementation::validate_id(id).is_err());
        }
    }
}

#[derive(Debug)]
pub enum DetailsError {
    Invalid,
    Missing,
    Mismatch,
    Store(RepositoryError),
}

pub async fn read_room(store: &dyn RoomRepository, id: &str) -> Result<Room, DetailsError> {
    if id.trim().is_empty() || id.len() > 40 || id.contains('\0') {
        return Err(DetailsError::Invalid);
    }
    let room = store
        .find_by_id(id)
        .await
        .map_err(DetailsError::Store)?
        .ok_or(DetailsError::Missing)?;
    if room.id != id {
        return Err(DetailsError::Mismatch);
    }
    Ok(room)
}

/// 建立已驗證會員的訊息。交易提交後才回傳可廣播的資料。
#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn submit_member_message<Writer>(
    chat: &crate::msg::msg2001::api_service::catalog::ChatService,
    writer: &Writer,
    room_id: String,
    content: String,
    member_id: String,
) -> Result<Option<ChatMessage>, Writer::Error>
where
    Writer: crate::common::sql_mapper::room_message::AuthorizedMessageWriter,
{
    let message = chat.send_member_message(room_id, content, member_id);
    if writer.persist(&message).await? {
        Ok(Some(message))
    } else {
        Ok(None)
    }
}
