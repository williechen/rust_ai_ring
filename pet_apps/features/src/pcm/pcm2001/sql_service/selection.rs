use crate::common::pet::SavedPet;

/// 查出屬於本機主人的寵物，並在同一筆交易紀錄選取。
pub(crate) async fn read_and_record(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: &str,
) -> Result<SavedPet, String> {
    let pet: SavedPet = sqlx::query_as(
        r#"SELECT id
            ,name
            ,species
        FROM pet_profile`
        WHERE id=?1
            AND owner_id='local-owner'"#,
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| "無法查詢寵物".to_owned())?
    .ok_or_else(|| "找不到可選的寵物".to_owned())?;

    sqlx::query(
        r#"INSERT INTO local_pet_selection(
                slot
                ,pet_id
            ) VALUES(1,?1)
            ON CONFLICT(slot)
            DO UPDATE
                SET pet_id=excluded.pet_id"#,
    )
    .bind(id)
    .execute(&mut **tx)
    .await
    .map_err(|_| "無法儲存選取".to_owned())?;
    Ok(pet)
}
