use sqlx::SqlitePool;

pub async fn read(pool: &SqlitePool, member_id: &str) -> Result<(String, String), sqlx::Error> {
    sqlx::query_as(
        r#"SELECT user_name
            ,user_email 
        FROM mbr_user 
        WHERE id=?1"#,
    )
    .bind(member_id)
    .fetch_one(pool)
    .await
}

/// 讀取既有會員是否仍須完成首次密碼修改。
pub async fn requires_password_change(
    pool: &SqlitePool,
    member: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
        .bind(member)
        .fetch_one(pool)
        .await
}
