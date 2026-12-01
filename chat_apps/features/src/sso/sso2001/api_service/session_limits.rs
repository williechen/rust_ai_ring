use crate::common::domain::ChatMessage;
use crate::common::domain::MessageAuthor;
use crate::common::domain::Room;
use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RepositoryError;
use crate::common::sql_mapper::room_message::RoomRepository;
use uuid::Uuid;
/// 會員登入工作階段的閒置期限。

pub const MEMBER_SESSION_IDLE_SECONDS: i64 = 86_400;
