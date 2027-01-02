//! PCM2001 寵物建立、選取與刪除的資料操作。
use crate::common::pet::SavedPet;
use crate::pcm::common::name::normalize_new_pet_name;
use crate::pcm::pcm2001::api_service::implementation as service;
use crate::pcm::pcm2001::sql_service::deletion::SqliteClosedPetDeletion;
use crate::pcm::pcm2001::sql_service::names::SqlitePetNames;

/// 寵物基本資料的操作入口；生活窗與活動狀態由 PML2001 管理。
#[derive(Clone)]
pub struct PetStore {
    names: SqlitePetNames,
}

impl PetStore {
    pub fn new(names: SqlitePetNames) -> Self {
        Self { names }
    }

    /// 生活窗已關閉後，依確認時的名稱刪除寵物。
    pub async fn delete_closed_profile(&self, id: &str, name: &str) -> Result<(), String> {
        service::delete(&SqliteClosedPetDeletion(self.names.pool.clone()), id, name).await
    }

    pub async fn profile(&self, id: &str) -> Result<SavedPet, String> {
        self.names.find(id).await
    }

    /// 記錄目前選取的寵物，不更動活動狀態。
    pub async fn select(&self, id: &str) -> Result<SavedPet, String> {
        let mut tx = self
            .names
            .pool
            .begin()
            .await
            .map_err(|_| "無法開始選取".to_owned())?;

        let pet = crate::pcm::pcm2001::sql_service::selection::read_and_record(&mut tx, id).await?;
        tx.commit().await.map_err(|_| "選取提交失敗".to_owned())?;
        Ok(pet)
    }

    pub async fn list(&self) -> Result<Vec<SavedPet>, String> {
        self.names.list().await
    }

    /// 主人、寵物與初始活動在同一交易完成；失敗時全部回滾，提交後才讀回結果。
    pub async fn create(&self, input: &str) -> Result<SavedPet, String> {
        self.names.create(&normalize_new_pet_name(input)?).await
    }
}

#[cfg(test)]
mod tests {
    #[sqlx::test(migrations = "./migrations")]
    async fn create_pet_persists(pool: sqlx::SqlitePool) {
        let store = crate::config::stores::pet_store(pool.clone());
        assert_eq!(store.create(" 小橘 ").await.unwrap().name, "小橘");

        let row: (String, String, String) =
            sqlx::query_as(r#"SELECT name,species,owner_id FROM pet_profile"#)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            row,
            ("小橘".into(), "tortoise".into(), "local-owner".into())
        );
        assert!(store.create("  ").await.is_err());

        let (count,): (i64,) = sqlx::query_as(r#"SELECT count(*) FROM pet_profile"#)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);

        let (violations,): (i64,) =
            sqlx::query_as(r#"SELECT count(*) FROM pragma_foreign_key_check"#)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(violations, 0);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn selecting_other_pet_changes_only_selected_slot(pool: sqlx::SqlitePool) {
        let store = crate::config::stores::pet_store(pool.clone());
        let orange = store.create("小橘").await.unwrap();
        let turtle = store.create("阿龜").await.unwrap();
        store.select(&orange.id).await.unwrap();
        store.select(&turtle.id).await.unwrap();
        assert_eq!(store.list().await.unwrap().len(), 2);
        let selected: String =
            sqlx::query_scalar("SELECT pet_id FROM local_pet_selection WHERE slot=1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(selected, turtle.id);
    }
}

#[cfg(test)]
mod create_name_tests {
    #[sqlx::test(migrations = "./migrations")]
    async fn bad_name_never_writes_owner_or_profile(pool: sqlx::SqlitePool) {
        let store = crate::config::stores::pet_store(pool.clone());
        let before: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM pet_owner), (SELECT count(*) FROM pet_profile)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        for name in ["小\0橘", "小\n橘", "小\t橘", "\u{7f}"] {
            assert!(store.create(name).await.is_err());
        }
        let after: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM pet_owner), (SELECT count(*) FROM pet_profile)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(after, before);
        let created = store.create("  小橘  ").await.unwrap();
        assert_eq!(created.name, "小橘");
        assert_eq!(store.profile(&created.id).await.unwrap(), created);
    }
}
