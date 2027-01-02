use crate::pml::pml2001::api_dto::implementation::ActivityStatus;
use sqlx::SqliteConnection;
use sqlx::SqlitePool;

pub const WALK: &str = "walk"; //散步
pub const SIT: &str = "sit"; //坐下

async fn local(conn: &mut SqliteConnection, id: &str) -> Result<(), String> {
    let found: bool = sqlx::query_scalar(
        r#"SELECT EXISTS(
            SELECT 1 
            FROM pet_profile 
            WHERE id=?1 
                AND owner_id='local-owner'
        )"#,
    )
    .bind(id)
    .fetch_one(conn)
    .await
    .map_err(|_| "無法驗證寵物".to_owned())?;

    if found {
        Ok(())
    } else {
        Err("找不到寵物".into())
    }
}

/// 在呼叫者交易內補齊基本活動，供建立寵物與既有寫入入口共用。
/// 重複呼叫不得產生重複基本活動，其他活動類型維持不變。
pub async fn ensure_pair(conn: &mut SqliteConnection, id: &str) -> Result<(), String> {
    local(conn, id).await?;

    for kind in [WALK, SIT] {
        sqlx::query(
            r#"INSERT INTO pet_activity(id
                ,pet_id
                ,owner_id
                ,activity_type
                ,is_activity
                ,is_use_ai
            ) 
            SELECT ?1
                ,?2
                ,'local-owner'
                ,?3
                ,0
                ,0 
            WHERE NOT EXISTS(
                SELECT 1 
                FROM pet_activity 
                WHERE pet_id=?2 
                    AND owner_id='local-owner' 
                    AND activity_type=?3
            )"#,
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(id)
        .bind(kind)
        .execute(&mut *conn)
        .await
        .map_err(|_| "無法建立基本活動".to_owned())?;
    }

    Ok(())
}

async fn normalize(conn: &mut SqliteConnection, id: &str) -> Result<(), String> {
    sqlx::query(
        r#"UPDATE pet_activity 
        SET is_activity=0
            ,updated_at=CURRENT_TIMESTAMP 
        WHERE pet_id=?1 
            AND owner_id='local-owner' 
            AND activity_type=?2 
            AND is_activity=1 
            AND EXISTS(
                SELECT 1 
                FROM pet_activity s 
                WHERE s.pet_id=?1 
                    AND s.owner_id='local-owner' 
                    AND s.activity_type=?3 
                    AND s.is_activity=1
            )"#,
    )
    .bind(id)
    .bind(WALK)
    .bind(SIT)
    .execute(conn)
    .await
    .map_err(|_| "無法保存坐下優先狀態".to_owned())?;

    Ok(())
}

async fn status_in(conn: &mut SqliteConnection, id: &str) -> Result<ActivityStatus, String> {
    local(&mut *conn, id).await?;

    let (outside, walk, sit): (bool, bool, bool) = sqlx::query_as(
        r#"SELECT EXISTS(
            SELECT 1 
            FROM pet_activity 
            WHERE pet_id=?1 
                AND owner_id='local-owner' 
                AND is_activity=1
        )
        ,EXISTS(
            SELECT 1 
            FROM pet_activity 
            WHERE pet_id=?1 
                AND owner_id='local-owner' 
                AND activity_type=?2 
                AND is_activity=1
        )
        ,EXISTS(
            SELECT 1 
            FROM pet_activity 
            WHERE pet_id=?1 
                AND owner_id='local-owner' 
                AND activity_type=?3 
                AND is_activity=1
        )"#,
    )
    .bind(id)
    .bind(WALK)
    .bind(SIT)
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| "無法讀取活動狀態".to_owned())?;

    if walk && sit {
        normalize(&mut *conn, id).await?;
    }

    let pref: i64 = sqlx::query_scalar(
        r#"SELECT COALESCE(is_default_closure,0) 
        FROM pet_profile 
        WHERE id=?1 
            AND owner_id='local-owner'"#,
    )
    .bind(id)
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| "無法讀取預設資格".to_owned())?;

    if !matches!(pref, 0 | 1) {
        return Err("預設資格資料不合法".into());
    }

    let labels: Vec<(String, String)> = sqlx::query_as(
        "SELECT code, value FROM codemap
         WHERE category = 'activity' AND code IN (?1, ?2) AND length(trim(value)) > 0
         ORDER BY CASE WHEN id = 'initial-' || code THEN 0 ELSE 1 END, id",
    )
    .bind(WALK)
    .bind(SIT)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| "無法讀取活動名稱".to_owned())?;
    let label = |code| {
        labels
            .iter()
            .find(|(key, _)| key == code)
            .map(|(_, text)| text.clone())
    };

    Ok(ActivityStatus {
        outside,
        roaming: walk && !sit,
        sitting: sit,
        default_caged: pref == 1,
        walk_label: label(WALK),
        sit_label: label(SIT),
    })
}

pub async fn status(pool: &SqlitePool, id: &str) -> Result<ActivityStatus, String> {
    let mut tx = pool.begin().await.map_err(|_| "無法讀取活動".to_owned())?;

    let state = status_in(&mut tx, id).await?;

    tx.commit()
        .await
        .map_err(|_| "活動讀取提交失敗".to_owned())?;
    Ok(state)
}

pub async fn set_default_caged(
    pool: &SqlitePool,
    id: &str,
    caged: bool,
) -> Result<ActivityStatus, String> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "無法開始預設資格交易".to_owned())?;

    local(&mut tx, id).await?;

    sqlx::query(
        r#"UPDATE pet_profile 
        SET is_default_closure=?1
            ,updated_at=CURRENT_TIMESTAMP 
        WHERE id=?2 
            AND owner_id='local-owner'"#,
    )
    .bind(caged)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|_| "無法保存預設資格".to_owned())?;

    let state = status_in(&mut tx, id).await?;

    tx.commit()
        .await
        .map_err(|_| "預設資格提交失敗".to_owned())?;

    Ok(state)
}
