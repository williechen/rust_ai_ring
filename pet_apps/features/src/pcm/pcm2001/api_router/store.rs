#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedPet {
    pub id: String,
    pub name: String,
    pub species: String,
}

#[derive(Clone)]
pub struct PetStore {
    pub pool: sqlx::SqlitePool,
}

impl PetStore {
    pub async fn prepare_idle_startup(&self) -> Result<Vec<SavedPet>, String> {
        crate::pml::pml2001::sql_service::idle::startup(&self.pool)
            .await
            .map(|rows| {
                rows.into_iter()
                    .map(|(id, name, species)| SavedPet { id, name, species })
                    .collect()
            })
    }

    pub(crate) async fn delete_closed_profile(&self, id: &str, name: &str) -> Result<(), String> {
        crate::pcm::pcm2001::api_service::implementation::delete(
            &crate::pcm::pcm2001::sql_service::deletion::SqliteClosedPetDeletion(self.pool.clone()),
            id,
            name,
        )
        .await
    }

    pub async fn delete(&self, id: &str, name: &str) -> Result<(), String> {
        crate::pcm::pcm2001::api_service::implementation::delete(
            &crate::pcm::pcm2001::sql_service::deletion::SqlitePetDeletion(self.pool.clone()),
            id,
            name,
        )
        .await
    }

    /// 僅更新本機主人指定寵物的名稱，不更動活動、預設或生活窗狀態。
    pub async fn rename(&self, id: &str, input: &str) -> Result<SavedPet, String> {
        let adapter = crate::pcm::pcm2002::sql_service::names::SqlitePetNames(self.pool.clone());
        let saved = crate::common::application::pet_names::rename_pet(&adapter, id, input).await?;
        Ok(SavedPet {
            id: saved.id,
            name: saved.name,
            species: saved.species,
        })
    }

    pub async fn profile(&self, id: &str) -> Result<SavedPet, String> {
        let adapter = crate::pcm::pcm2002::sql_service::names::SqlitePetNames(self.pool.clone());
        let pet = crate::common::application::pet_names::read_pet(&adapter, id).await?;
        Ok(SavedPet {
            id: pet.id,
            name: pet.name,
            species: pet.species,
        })
    }

    pub async fn active(&self) -> Result<Option<SavedPet>, String> {
        crate::common::application::pet_names::active_pet(
            &crate::pcm::pcm2002::sql_service::names::SqlitePetNames(self.pool.clone()),
        )
        .await
        .map(|p| {
            p.map(|p| SavedPet {
                id: p.id,
                name: p.name,
                species: p.species,
            })
        })
    }
    pub async fn select(&self, id: &str) -> Result<SavedPet, String> {
        self.select_profile(id, true).await
    }

    pub async fn select_for_window(&self, id: &str) -> Result<SavedPet, String> {
        self.select_profile(id, false).await
    }

    async fn select_profile(&self, id: &str, legacy_activate: bool) -> Result<SavedPet, String> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| "無法開始選取".to_owned())?;

        let row: (String, String, String) = sqlx::query_as(
            r#"SELECT id
                ,name
                ,species 
            FROM pet_profile 
            WHERE id=?1 
                AND owner_id='local-owner'"#,
        )
        .bind(id)
        .fetch_optional(&mut *tx)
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
        .execute(&mut *tx)
        .await
        .map_err(|_| "無法儲存選取".to_owned())?;

        if legacy_activate {
            crate::pml::pml2001::sql_service::activity::set_caged_in(&mut tx, id, false).await?;
        }

        tx.commit().await.map_err(|_| "選取提交失敗".to_owned())?;
        Ok(SavedPet {
            id: row.0,
            name: row.1,
            species: row.2,
        })
    }

    pub async fn list(&self) -> Result<Vec<SavedPet>, String> {
        let adapter = crate::pcm::pcm2002::sql_service::names::SqlitePetNames(self.pool.clone());
        crate::common::application::pet_names::list_pets(&adapter)
            .await
            .map(|rows| {
                rows.into_iter()
                    .map(|p| SavedPet {
                        id: p.id,
                        name: p.name,
                        species: p.species,
                    })
                    .collect()
            })
    }

    // 建立用例只回傳已提交的身分與名稱，不以清單讀回結果重新建立。
    // 主人、寵物與初始活動必須在同一交易完成，
    // 失敗時沿原交易回滾，提交後才讀回建立結果。
    pub async fn create(&self, input: &str) -> Result<SavedPet, String> {
        crate::common::application::pet_names::create_pet(
            &crate::pcm::pcm2002::sql_service::names::SqlitePetNames(self.pool.clone()),
            input,
        )
        .await
        .map(|p| SavedPet {
            id: p.id,
            name: p.name,
            species: p.species,
        })
    }

    pub async fn uncaged(&self) -> Result<Vec<SavedPet>, String> {
        let rows = crate::common::application::pet_names::uncaged_pets(
            &crate::pcm::pcm2002::sql_service::names::SqlitePetNames(self.pool.clone()),
        )
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| SavedPet {
                id: row.id,
                name: row.name,
                species: row.species,
            })
            .collect())
    }

    pub async fn set_caged(&self, id: &str, caged: bool) -> Result<(), String> {
        crate::pml::pml2001::sql_service::activity::set_caged(&self.pool, id, caged).await
    }

    pub async fn read_caged(&self, id: &str) -> Result<bool, String> {
        crate::pml::pml2001::api_service::implementation::read(
            &crate::pml::pml2001::sql_service::cage_query::SqliteCageQuery(self.pool.clone()),
            id,
        )
        .await
    }

    pub async fn activity_status(
        &self,
        id: &str,
    ) -> Result<crate::pml::pml2001::api_dto::implementation::ActivityStatus, String> {
        crate::pml::pml2001::sql_service::activity::status(&self.pool, id).await
    }

    pub async fn snapshot(
        &self,
        id: &str,
    ) -> Result<crate::pml::pml2001::sql_service::activity::ActivitySnapshot, String> {
        crate::pml::pml2001::sql_service::activity::snapshot(&self.pool, id).await
    }

    pub async fn restore(
        &self,
        id: &str,
        s: &crate::pml::pml2001::sql_service::activity::ActivitySnapshot,
    ) -> Result<(), String> {
        crate::pml::pml2001::sql_service::activity::restore(&self.pool, id, s).await
    }

    pub async fn switch_activity(
        &self,
        id: &str,
        walking: bool,
    ) -> Result<crate::pml::pml2001::api_dto::implementation::ActivityStatus, String> {
        crate::pml::pml2001::sql_service::activity::switch(&self.pool, id, walking).await
    }

    pub async fn set_default_caged(
        &self,
        id: &str,
        caged: bool,
    ) -> Result<crate::pml::pml2001::api_dto::implementation::ActivityStatus, String> {
        crate::pml::pml2001::sql_service::activity::set_default_caged(&self.pool, id, caged).await
    }

    pub async fn prepare_startup(&self) -> Result<Vec<SavedPet>, String> {
        crate::pml::pml2001::sql_service::activity::prepare_startup(&self.pool)
            .await
            .map(|rows| {
                rows.into_iter()
                    .map(|(id, name, species)| SavedPet { id, name, species })
                    .collect()
            })
    }

    pub async fn default_pets(&self) -> Result<Vec<SavedPet>, String> {
        crate::common::application::pet_names::default_pets(
            &crate::pcm::pcm2002::sql_service::names::SqlitePetNames(self.pool.clone()),
        )
        .await
        .map(|rows| {
            rows.into_iter()
                .map(|p| SavedPet {
                    id: p.id,
                    name: p.name,
                    species: p.species,
                })
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::pcm::pcm2001::api_router::store::*;
    #[sqlx::test(migrations = "./migrations")]
    async fn create_pet_persists(pool: sqlx::SqlitePool) {
        let store = PetStore { pool: pool.clone() };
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
    async fn caged_pet_is_not_active(pool: sqlx::SqlitePool) {
        let store = PetStore { pool };
        let pet = store.create("阿龜").await.unwrap();
        store.select(&pet.id).await.unwrap();
        store.set_caged(&pet.id, true).await.unwrap();
        assert_eq!(store.active().await.unwrap(), None);
        store.select(&pet.id).await.unwrap();
        assert_eq!(store.active().await.unwrap(), Some(pet));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn selecting_other_pet_changes_only_active_slot(pool: sqlx::SqlitePool) {
        let store = PetStore { pool: pool.clone() };
        let orange = store.create("小橘").await.unwrap();
        let turtle = store.create("阿龜").await.unwrap();
        store.select(&orange.id).await.unwrap();
        assert_eq!(store.active().await.unwrap(), Some(orange.clone()));
        store.select(&turtle.id).await.unwrap();
        assert_eq!(store.active().await.unwrap(), Some(turtle.clone()));
        assert_eq!(store.list().await.unwrap().len(), 2);
        let selected: String =
            sqlx::query_scalar("SELECT pet_id FROM local_pet_selection WHERE slot=1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(selected, turtle.id);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn restart_restores_all_uncaged_not_just_selected(pool: sqlx::SqlitePool) {
        let store = PetStore { pool: pool.clone() };
        let first = store.create("小橘").await.unwrap();
        let caged = store.create("阿龜").await.unwrap();
        let third = store.create("小白").await.unwrap();
        store.select(&first.id).await.unwrap();
        store.select(&third.id).await.unwrap();
        store.set_caged(&caged.id, true).await.unwrap();
        assert_eq!(store.active().await.unwrap(), Some(third.clone()));

        // 模擬程式重啟：以同一持久化 DB 重新建立 Store，不依賴 Runtime 記憶體。
        let restarted = PetStore { pool: pool.clone() };
        let pets = restarted.uncaged().await.unwrap();
        let ids: std::collections::HashSet<_> = pets.into_iter().map(|p| p.id).collect();
        assert_eq!(ids, [first.id, third.id].into_iter().collect());
        assert!(!ids.contains(&caged.id));
    }
}

#[cfg(test)]
mod create_name_tests {
    use crate::pcm::pcm2001::api_router::store::PetStore;

    #[sqlx::test(migrations = "./migrations")]
    async fn bad_name_never_writes_owner_or_profile(pool: sqlx::SqlitePool) {
        let store = PetStore { pool: pool.clone() };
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

#[cfg(test)]
mod cage_caller_tests {
    use crate::pcm::pcm2001::api_router::store::PetStore;

    #[sqlx::test(migrations = "./migrations")]
    async fn live_store_cages_only_one_saved_pet(pool: sqlx::SqlitePool) {
        let store = PetStore { pool: pool.clone() };
        let first = store.create("小橘").await.unwrap();
        let second = store.create("阿龜").await.unwrap();
        store.set_caged(&first.id, false).await.unwrap();
        store.set_caged(&second.id, true).await.unwrap();
        let first_flag: i64 =
            sqlx::query_scalar(r#"SELECT NOT EXISTS(SELECT 1 FROM pet_activity a WHERE a.pet_id=pet_profile.id AND a.owner_id=pet_profile.owner_id AND a.is_activity=1) FROM pet_profile WHERE id=?1"#)
                .bind(&first.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        let second_flag: i64 =
            sqlx::query_scalar(r#"SELECT NOT EXISTS(SELECT 1 FROM pet_activity a WHERE a.pet_id=pet_profile.id AND a.owner_id=pet_profile.owner_id AND a.is_activity=1) FROM pet_profile WHERE id=?1"#)
                .bind(&second.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!((first_flag, second_flag), (0, 1));
        assert!(store.set_caged("not-a-pet", true).await.is_err());
    }
}
