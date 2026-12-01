use crate::common::domain::Room;
use sqlx::FromRow;
#[derive(Debug, FromRow)]
pub struct RoomRow {
    pub id: String,
    pub category_room_id: String,
    pub category_label: Option<String>,
    pub name: String,
}

impl From<RoomRow> for Room {
    fn from(row: RoomRow) -> Self {
        Self {
            id: row.id,
            category_room_id: row.category_room_id,
            category_label: row.category_label,
            name: row.name,
        }
    }
}
