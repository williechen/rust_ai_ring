use crate::common::domain::Room;
use crate::common::sql_mapper::room_message::RepositoryError;
use crate::common::sql_mapper::room_message::RoomRepository;
use crate::rom::rom2001::sql_service::row::RoomRow;
use async_trait::async_trait;
use sqlx::SqlitePool;

#[derive(Clone)]
pub struct SqliteRoomRepository {
    pool: SqlitePool,
}

impl SqliteRoomRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl RoomRepository for SqliteRoomRepository {
    async fn directory(&self, query: &str, category: &str) -> Result<Vec<Room>, RepositoryError> {
        let escaped = query
            .trim()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        sqlx::query_as::<_, RoomRow>(
            r#"SELECT r.id
                ,r.category_room_id
                ,r.name
                ,c.value AS category_label 
            FROM rooms r 
            JOIN codemap c 
                ON c.category='room_category' 
                AND c.code=r.category_room_id 
            WHERE (?1='' 
               OR r.name LIKE ?2 ESCAPE '\'
            ) 
                AND (?3='' 
                    OR r.category_room_id=?3
                ) 
            ORDER BY r.name
                ,r.id"#,
        )
        .bind(query)
        .bind(format!("%{escaped}%"))
        .bind(category)
        .fetch_all(&self.pool)
        .await
        .map(|rows| {
            rows.into_iter()
                .map(crate::common::domain::Room::from)
                .collect()
        })
        .map_err(|e| {
            crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(e.to_string())
        })
    }

    async fn categories(
        &self,
    ) -> Result<Vec<crate::common::sql_mapper::room_message::RoomCategory>, RepositoryError> {
        crate::common::room_categories::list(&self.pool)
            .await
            .map(|rows| {
                rows.into_iter()
                    .map(
                        |(code, label)| crate::common::sql_mapper::room_message::RoomCategory {
                            code,
                            label,
                        },
                    )
                    .collect()
            })
            .map_err(|e| {
                crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(
                    e.to_string(),
                )
            })
    }

    async fn find_by_id(&self, room_id: &str) -> Result<Option<Room>, RepositoryError> {
        sqlx::query_as::<_, RoomRow>(
            r#"SELECT id
                , category_room_id
                , NULL AS category_label
                , name
            FROM rooms
            WHERE id = $1
            "#,
        )
        .bind(room_id)
        .fetch_optional(&self.pool)
        .await
        .map(|row| row.map(crate::common::domain::Room::from))
        .map_err(|error| {
            crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(
                error.to_string(),
            )
        })
    }

    async fn list(&self) -> Result<Vec<Room>, RepositoryError> {
        sqlx::query_as::<_, RoomRow>(
            r#"SELECT r.id
                , r.category_room_id
                , r.name
                , c.value AS category_label
            FROM rooms r 
            JOIN codemap c 
                ON c.category='room_category' 
                AND c.code=r.category_room_id
            ORDER BY r.name
                , r.id"#,
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| {
            rows.into_iter()
                .map(crate::common::domain::Room::from)
                .collect()
        })
        .map_err(|e| {
            crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(e.to_string())
        })
    }

    async fn search_by_name(&self, query: &str) -> Result<Vec<Room>, RepositoryError> {
        // 跳脫 LIKE 特殊字元，讓輸入作為字面名稱比對，不作為 SQL 樣式。
        let literal = query
            .trim()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{literal}%");

        sqlx::query_as::<_, RoomRow>(
            r#"SELECT r.id
                , r.category_room_id
                , r.name
                , c.value AS category_label
            FROM rooms r 
            JOIN codemap c 
                ON c.category='room_category' 
                AND c.code=r.category_room_id
            WHERE r.name LIKE ?1 ESCAPE '\'
            ORDER BY r.name
                , r.id"#,
        )
        .bind(pattern)
        .fetch_all(&self.pool)
        .await
        .map(|rows| {
            rows.into_iter()
                .map(crate::common::domain::Room::from)
                .collect()
        })
        .map_err(|e| {
            crate::common::sql_mapper::room_message::RepositoryError::RoomAccessError(e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::SqlitePool;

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
}
