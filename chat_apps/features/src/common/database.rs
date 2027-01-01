pub async fn migrate(pool: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use sqlx::SqlitePool;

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
