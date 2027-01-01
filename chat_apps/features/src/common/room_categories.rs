//! 房間分類字典的唯一讀取位置；目錄、建房與本人入口頁共用。
use sqlx::SqlitePool;

/// 分類代碼與顯示名稱只由房間分類字典讀取。
pub async fn list(pool: &SqlitePool) -> Result<Vec<(String, String)>, sqlx::Error> {
    sqlx::query_as(
        r#"SELECT code
            ,value 
        FROM codemap 
        WHERE category='room_category' 
        ORDER BY 
            CASE 
                WHEN code='default-category' THEN 0 
            ELSE 1 END
            ,code"#,
    )
    .fetch_all(pool)
    .await
}
