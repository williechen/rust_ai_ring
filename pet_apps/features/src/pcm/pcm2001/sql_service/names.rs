//! PCM2001 寵物基本資料的 SQLite 存取。
use crate::common::pet::{BaseActivities, PetProfiles, SavedPet, StoreFuture};
use std::sync::Arc;

/// 寵物基本資料 DAO；建立時的基本活動由組裝入口注入。
#[derive(Clone)]
pub struct SqlitePetNames {
    pub pool: sqlx::SqlitePool,
    pub activities: Arc<dyn BaseActivities>,
}

impl PetProfiles for SqlitePetNames {
    fn find<'a>(&'a self, id: &'a str) -> StoreFuture<'a, SavedPet> {
        Box::pin(self.find(id))
    }
}

impl SqlitePetNames {
    pub(crate) async fn create(&self, name: &str) -> Result<SavedPet, String> {
        let id = uuid::Uuid::new_v4().to_string();

        let mut tx = self.pool.begin().await.map_err(|_| "無法開始儲存")?;

        sqlx::query(
            r#"INSERT INTO pet_owner(id
                ,name
            ) VALUES('local-owner','本機使用者') ON CONFLICT(id) DO NOTHING"#,
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| "無法儲存主人")?;

        sqlx::query(
            r#"INSERT INTO pet_profile(id
                ,name
                ,species
                ,owner_id
                ,is_default_closure
            ) VALUES(?1,?2,'tortoise','local-owner',1)"#,
        )
        .bind(&id)
        .bind(&name)
        .execute(&mut *tx)
        .await
        .map_err(|_| "無法儲存寵物")?;

        self.activities.create_in(&mut tx, &id).await?;

        tx.commit().await.map_err(|_| "寵物提交失敗")?;

        sqlx::query_as(
            r#"SELECT id
                ,name
                ,species 
            FROM pet_profile 
            WHERE id=?1 
                AND owner_id='local-owner'"#,
        )
        .bind(&id)
        .fetch_one(&self.pool)
        .await
        .map_err(|_| "已提交但讀回失敗，請先查核資料，勿立即重送".into())
    }

    pub(crate) async fn list(&self) -> Result<Vec<SavedPet>, String> {
        sqlx::query_as(
            r#"SELECT id
                ,name
                ,species 
            FROM pet_profile 
            WHERE owner_id='local-owner' 
            ORDER BY name
                ,id"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| "無法讀取已儲存寵物".into())
    }
    pub(crate) async fn find(&self, id: &str) -> Result<SavedPet, String> {
        let row: Option<SavedPet> = sqlx::query_as(
            r#"SELECT id
                ,name
                ,species 
            FROM pet_profile 
            WHERE id=?1 
                AND owner_id='local-owner'"#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| "無法讀取寵物")?;
        row.ok_or_else(|| "找不到寵物".into())
    }
}
