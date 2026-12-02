use crate::common::domain::ChatMessage;
use crate::common::domain::MessageAuthor;
use crate::common::domain::Room;
use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RepositoryError;
use crate::common::sql_mapper::room_message::RoomRepository;
use uuid::Uuid;
/// 表單與 JSON 建房共用；保留合法輸入原字串。

pub fn validate_room_name(name: &str) -> Result<(), &'static str> {
    if name.trim().is_empty() {
        return Err("聊天室名稱不得為空白");
    }
    if name.len() > 200 {
        return Err("聊天室名稱最多 200 UTF-8 bytes");
    }
    if name.chars().any(char::is_control) {
        return Err("聊天室名稱不得含控制字元");
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CreateRoom {
    pub id: String,
    pub category_room_id: String,
    pub name: String,
}

pub async fn create_room(
    room_repository: &dyn RoomRepository,
    input: CreateRoom,
) -> Result<Room, RepositoryError> {
    let room = Room {
        id: input.id,
        category_room_id: input.category_room_id,
        category_label: None,
        name: input.name,
    };
    room_repository.create(&room).await?;
    Ok(room)
}

#[cfg(test)]
mod room_name_tests {
    use crate::rom::rom2001::api_service::create::validate_room_name;

    #[test]
    fn room_name_policy_is_utf8_bytes_and_control_safe() {
        for ok in ["中文房間", " 房間 ", &"a".repeat(200)] {
            assert_eq!(validate_room_name(ok), Ok(()));
        }
        for bad in [
            "",
            "  ",
            "房\n間",
            "房\t間",
            "房\r間",
            "房\0間",
            "\u{7f}",
            &"房".repeat(67),
        ] {
            assert!(validate_room_name(bad).is_err(), "{bad:?}");
        }
    }
}
