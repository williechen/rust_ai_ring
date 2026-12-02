use crate::common::domain::Room;
use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RepositoryError;
use crate::common::sql_mapper::room_message::RoomRepository;

use crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository;
use crate::rom::rom2001::sql_service::row::RoomRow;

use async_trait::async_trait;

use sqlx::FromRow;
use sqlx::SqlitePool;

#[derive(Clone)]
pub struct SqliteMessageRepository {
    pool: sqlx::SqlitePool,
}

impl SqliteMessageRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl MessageRepository for SqliteMessageRepository {
    async fn create(
        &self,
        message: &crate::common::domain::ChatMessage,
    ) -> Result<(), RepositoryError> {
        // 只在儲存轉接器將領域作者列舉映射到既有資料欄位。
        let (kind, author_id): (&str, Option<&str>) = match &message.author {
            crate::common::domain::MessageAuthor::AnonymousUser => ("anonymous_user", None),
            crate::common::domain::MessageAuthor::User { user_id } => ("user", Some(user_id)),
            crate::common::domain::MessageAuthor::Ai { persona_id } => ("ai", Some(persona_id)),
            crate::common::domain::MessageAuthor::System => ("system", None),
        };
        // 以參數綁定寫入訊息，不將訊息內容拼接成 SQL。
        sqlx::query(
            "INSERT INTO messages (id
                , room_id
                , author_kind
                , author_id
                , content
            ) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(&message.id)
        .bind(&message.room_id)
        .bind(kind)
        .bind(author_id)
        .bind(&message.content)
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(|e| {
            crate::common::sql_mapper::room_message::RepositoryError::MessageAccessError(
                e.to_string(),
            )
        })
    }

    async fn list_by_room(
        &self,
        room_id: &str,
    ) -> Result<Vec<crate::common::domain::ChatMessage>, RepositoryError> {
        // 只讀指定房間最後一百筆，依插入順序重建訊息。
        let rows: Vec<(String, String, String, Option<String>, String)> = sqlx::query_as(
            r#"SELECT id
                ,room_id
                ,author_kind
                ,author_id
                ,content
            FROM (
                SELECT rowid AS seq
                    ,id
                    ,room_id
                    ,author_kind
                    ,author_id
                    ,content
                FROM messages 
                WHERE room_id=?1 
                ORDER BY rowid DESC 
                LIMIT 100
            )
            ORDER BY seq ASC"#,
        )
        .bind(room_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| {
            crate::common::sql_mapper::room_message::RepositoryError::MessageAccessError(
                e.to_string(),
            )
        })?;
        rows.into_iter()
            .map(|(id, room_id, kind, author_id, content)| {
                let author = match (kind.as_str(), author_id) {
                    ("anonymous_user", None) => crate::common::domain::MessageAuthor::AnonymousUser,
                    ("user", Some(user_id)) => crate::common::domain::MessageAuthor::User { user_id },
                    ("ai", Some(persona_id)) => crate::common::domain::MessageAuthor::Ai { persona_id },
                    ("system", None) => crate::common::domain::MessageAuthor::System,
                    _ => return Err(crate::common::sql_mapper::room_message::RepositoryError::MessageAccessError("作者資料無效".into())),
                };
                Ok(crate::common::domain::ChatMessage {
                    id,
                    room_id,
                    author,
                    content,
                })
            })
            .collect()
    }
}
