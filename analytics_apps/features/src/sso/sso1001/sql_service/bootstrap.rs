//! 預設管理員初始化的 PostgreSQL 讀寫。

/// 讀取既有管理員；空帳號庫回傳 `None`，非空但缺管理員時拒絕初始化。
pub(crate) async fn existing_admin(pool: &sqlx::PgPool) -> Result<Option<String>, String> {
    let (admins, total): (Vec<String>, i64) = sqlx::query_as(
        "SELECT COALESCE(array_agg(id) FILTER (WHERE lower(user_acnt)='admin'), '{}'), count(*) FROM uac_user",
    )
    .fetch_one(pool)
    .await
    .map_err(|_| "無法查核帳號庫".to_owned())?;
    match admins.as_slice() {
        [id] => Ok(Some(id.clone())),
        [] if total == 0 => Ok(None),
        [] => Err("非空帳號庫缺管理員；不自動重建預設帳密".into()),
        _ => Err("管理員身分重複；停止初始化，需人工查核".into()),
    }
}

/// 只在空帳號庫建立預設管理員；其他程序已先建立時回傳 `None`。
pub(crate) async fn create_admin(
    pool: &sqlx::PgPool,
    password_hash: &str,
) -> Result<Option<String>, String> {
    let id = uuid::Uuid::new_v4().to_string();
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "無法開始初始化".to_owned())?;
    // 空庫條件與唯一帳號索引決定唯一勝出者，不鎖資料表。
    let created = sqlx::query(
        "INSERT INTO uac_user (id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at)
         SELECT $1,'admin',$2,'admin@localhost.invalid','管理員','active',TRUE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP
         WHERE NOT EXISTS(SELECT 1 FROM uac_user)
         ON CONFLICT DO NOTHING",
    )
    .bind(&id)
    .bind(password_hash)
    .execute(&mut *tx)
    .await
    .map_err(|_| "管理員寫入失敗".to_owned())?;
    if created.rows_affected() == 0 {
        return Ok(None);
    }
    sqlx::query(
        "INSERT INTO uac_user_role(user_id,role_id,created_at) VALUES($1,'analytics-admin',now()) ON CONFLICT DO NOTHING",
    )
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|_| "管理員角色寫入失敗".to_owned())?;
    tx.commit().await.map_err(|_| "管理員提交失敗".to_owned())?;
    Ok(Some(id))
}
