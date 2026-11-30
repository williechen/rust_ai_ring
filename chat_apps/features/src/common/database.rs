use crate::common::domain::Room;
use crate::common::sql_mapper::room_message::MessageRepository;
use crate::common::sql_mapper::room_message::RepositoryError;
use crate::common::sql_mapper::room_message::RoomRepository;
use crate::msg::msg2001::sql_service::messages::SqliteMessageRepository;
use crate::rom::rom2001::sql_service::rooms::SqliteRoomRepository;
use crate::rom::rom2001::sql_service::row::RoomRow;
use async_trait::async_trait;
use sqlx::FromRow;
use sqlx::SqlitePool;
pub async fn connect(database_url: &str) -> Result<sqlx::SqlitePool, sqlx::Error> {
    sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
}

pub async fn migrate(pool: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    +    use crate::common::database::*;

    #[sqlx::test(migrations = "./migrations")]
    async fn test_room_repository_find_by_id(pool: SqlitePool) {
        sqlx::query(
            r#"INSERT INTO rooms (id
                ,category_room_id
                ,name
                ,desc
                ,created_at
                ,updated_at
            ) VALUES ($1, $2, $3, '', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            "#,
        )
        .bind("room-rust")
        .bind("category-programming")
        .bind("Rust")
        .execute(&pool)
        .await
        .expect("Failed to seed test room");

        let repo = SqliteRoomRepository::new(pool);

        let room = repo
            .find_by_id("room-rust")
            .await
            .expect("room query should succeed")
            .expect("room-rust should exist");

        assert_eq!(room.id, "room-rust");
        assert_eq!(room.category_room_id, "category-programming");
        assert_eq!(room.name, "Rust");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_room_repository_create_then_find(pool: SqlitePool) {
        let repo = SqliteRoomRepository::new(pool);

        let room = Room {
            id: "room-create-test".to_string(),
            category_room_id: "default-category".to_string(),
            category_label: None,
            name: "Created Room".to_string(),
        };

        repo.create(&room)
            .await
            .expect("room create should succeed");

        let saved = repo
            .find_by_id(&room.id)
            .await
            .expect("room lookup should succeed")
            .expect("created room should exist");

        assert_eq!(saved, room);
    }

    // 測試透過正式儲存介面驗證房間與訊息資料。
    // 每個 SQLx 測試先套用遷移，並使用彼此獨立的資料庫。
    async fn insert_test_room(pool: &SqlitePool, id: &str) {
        sqlx::query(
            "INSERT INTO rooms (id, category_room_id, name, desc, created_at, updated_at)
         VALUES ($1, $2, $3, '', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
        )
        .bind(id)
        .bind("category-programming")
        .bind("整合測試房間")
        .execute(pool)
        .await
        .expect("建立測試房間");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_message_repository_all_author_kinds(pool: SqlitePool) {
        use crate::common::domain::ChatMessage;
        use crate::common::domain::MessageAuthor;
        use crate::common::sql_mapper::room_message::MessageRepository;

        insert_test_room(&pool, "message-room").await;
        let repo = SqliteMessageRepository::new(pool.clone());
        let inputs = [
            (
                "msg-anon",
                MessageAuthor::AnonymousUser,
                "anonymous_user",
                None,
            ),
            (
                "msg-user",
                MessageAuthor::User {
                    user_id: "u-1".into(),
                },
                "user",
                Some("u-1"),
            ),
            (
                "msg-ai",
                MessageAuthor::Ai {
                    persona_id: "p-1".into(),
                },
                "ai",
                Some("p-1"),
            ),
            ("msg-system", MessageAuthor::System, "system", None),
        ];
        for (id, author, expected_kind, expected_author_id) in inputs {
            let message = ChatMessage {
                id: id.to_string(),
                room_id: "message-room".to_string(),
                author,
                content: format!("內容-{id}"),
            };
            repo.create(&message).await.expect("寫入訊息");
            let row: (String, String, String, Option<String>, String) = sqlx::query_as(
                "SELECT id, room_id, author_kind, author_id, content
                 FROM messages WHERE id = $1",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("重新查詢訊息");
            assert_eq!(row.0, id);
            assert_eq!(row.1, "message-room");
            assert_eq!(row.2, expected_kind);
            assert_eq!(row.3.as_deref(), expected_author_id);
            assert_eq!(row.4, format!("內容-{id}"));
        }
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_message_repository_rejects_missing_room(pool: SqlitePool) {
        use crate::common::sql_mapper::room_message::MessageRepository;
        let repo = SqliteMessageRepository::new(pool);
        let message = crate::common::domain::ChatMessage {
            id: "orphan-message".to_string(),
            room_id: "missing-room".to_string(),
            author: crate::common::domain::MessageAuthor::AnonymousUser,
            content: "不應成功".to_string(),
        };
        assert!(
            repo.create(&message).await.is_err(),
            "FK 應拒絕不存在的房間"
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_message_schema_rejects_invalid_author_and_length(pool: SqlitePool) {
        insert_test_room(&pool, "constraint-room").await;
        // 直接核對資料庫檢查與長度限制，因為領域介面不會產生非法列舉值。
        for (id, kind, author_id) in [
            ("bad-user", "user", None),
            ("bad-anon", "anonymous_user", Some("unexpected")),
            ("bad-kind", "unknown", None),
        ] {
            let result = sqlx::query(
                "INSERT INTO messages (id, room_id, author_kind, author_id, content)
             VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(id)
            .bind("constraint-room")
            .bind(kind)
            .bind(author_id)
            .bind("測試內容")
            .execute(&pool)
            .await;
            assert!(result.is_err(), "{id} 應被資料庫約束拒絕");
        }
        let long_id = "x".repeat(41);
        let result = sqlx::query(
            "INSERT INTO messages (id, room_id, author_kind, content)
         VALUES ($1, $2, $3, $4)",
        )
        .bind(&long_id)
        .bind("constraint-room")
        .bind("system")
        .bind("不應成功")
        .execute(&pool)
        .await;

        assert!(!result.is_err(), "id VARCHAR(40) 不應接受 41 字元");
    }
}