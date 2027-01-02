pub struct SqliteClosedPetDeletion(pub sqlx::SqlitePool);

/// 在同一生命週期鎖內確認生活窗不存在後，才執行正式原生刪除。
impl crate::pcm::pcm2001::api_service::implementation::PetDeletion for SqliteClosedPetDeletion {
    async fn delete(&self, id: &str, name: &str) -> Result<(), String> {
        delete_profile(&self.0, id, name).await
    }
}

async fn delete_profile(pool: &sqlx::SqlitePool, id: &str, name: &str) -> Result<(), String> {
    // 確認名稱與刪除在同一寫入交易，避免確認後才被改名。
    let mut tx = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|_| "無法開始刪除")?;

    let current: Option<String> =
        sqlx::query_scalar("SELECT name FROM pet_profile WHERE id=? AND owner_id='local-owner'")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| "無法查詢刪除對象")?;

    let Some(current) = current else {
        return Err("找不到可刪除的寵物".into());
    };

    if current != name {
        return Err("名稱已變更，請重新載入清單後確認".into());
    }

    for statement in [
        "DELETE FROM pet_extra WHERE pet_id=? AND owner_id='local-owner'",
        "DELETE FROM pet_study WHERE pet_id=? AND owner_id='local-owner'",
        "DELETE FROM pet_life_log WHERE pet_id=? AND owner_id='local-owner'",
        "DELETE FROM pet_activity WHERE pet_id=? AND owner_id='local-owner'",
    ] {
        sqlx::query(statement)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|_| "刪除失敗，資料未變更")?;
    }

    sqlx::query("DELETE FROM pet_profile WHERE id=? AND owner_id='local-owner'")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|_| "刪除失敗，資料未變更")?;
    tx.commit().await.map_err(|_| "刪除提交失敗")?;

    Ok(())
}
