use sqlx::{Sqlite, SqlitePool, Transaction};

/// 將新房間和房主寫入同一建房交易。
pub(crate) async fn record_owner(
    tx: &mut Transaction<'_, Sqlite>,
    room: &str,
    member: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO mbr_room(id,mbr_user_id,room_role,room_id,room_status) VALUES(?1,?2,'owner',?1,'open')")
        .bind(room).bind(member).execute(&mut **tx).await?;
    Ok(())
}

/// 只讀已明確建立房主關聯的房間。
pub(crate) async fn list_owned(
    pool: &SqlitePool,
    member: &str,
    query: &str,
) -> Result<Vec<(String, String)>, sqlx::Error> {
    let literal = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = format!("%{literal}%");
    sqlx::query_as("SELECT r.id,r.name FROM rooms r WHERE EXISTS (SELECT 1 FROM mbr_room a WHERE a.room_id=r.id AND a.mbr_user_id=?1 AND a.room_role='owner') AND (?2='' OR r.name LIKE ?3 ESCAPE '\\') ORDER BY r.created_at DESC,r.id")
        .bind(member).bind(query).bind(pattern).fetch_all(pool).await
}
