//! PML2001 活動與生活窗資格的儲存入口。
use crate::common::pet::{BaseActivities, PetProfiles, SavedPet, StoreFuture};
use crate::pml::pml2001::api_dto::implementation::ActivityStatus;
use crate::pml::pml2001::sql_mapper::{IdleChoiceStore, LifeWindowStore, RoamEligibilityStore};
use crate::pml::pml2001::sql_service::activity;
use crate::pml::pml2001::sql_service::idle;
use std::sync::Arc;

/// 活動狀態的操作入口；寵物基本資料由注入的介面讀取。
#[derive(Clone)]
pub struct ActivityStore {
    pool: sqlx::SqlitePool,
    profiles: Arc<dyn PetProfiles>,
}

impl ActivityStore {
    pub fn new(pool: sqlx::SqlitePool, profiles: Arc<dyn PetProfiles>) -> Self {
        Self { pool, profiles }
    }

    pub async fn prepare_idle_startup(&self) -> Result<Vec<SavedPet>, String> {
        idle::startup(&self.pool).await
    }

    pub async fn activity_status(&self, id: &str) -> Result<ActivityStatus, String> {
        activity::status(&self.pool, id).await
    }

    pub async fn set_default_caged(&self, id: &str, caged: bool) -> Result<ActivityStatus, String> {
        activity::set_default_caged(&self.pool, id, caged).await
    }
}

impl LifeWindowStore for ActivityStore {
    type Profile = SavedPet;

    async fn load_profile(&self, id: &str) -> Result<SavedPet, String> {
        self.profiles.find(id).await
    }

    async fn check_activity(&self, id: &str) -> Result<(), String> {
        self.activity_status(id).await.map(|_| ())
    }
}

impl RoamEligibilityStore for ActivityStore {
    async fn walk_enabled(&self, id: &str) -> Result<bool, String> {
        self.activity_status(id)
            .await
            .map(|activity| activity.roaming)
    }
}

impl IdleChoiceStore for ActivityStore {
    async fn write_choice(&self, id: &str, choice: &str) -> Result<(), String> {
        idle::configure(&self.pool, id, choice).await
    }

    async fn read_choice(&self, id: &str, outside: bool) -> Result<ActivityStatus, String> {
        let mut state = self.activity_status(id).await?;
        state.outside = outside;
        Ok(state)
    }
}

/// 在 PCM2001 建立寵物的交易內補齊散步與坐下兩種基本活動。
pub struct SqliteBaseActivities;

impl BaseActivities for SqliteBaseActivities {
    fn create_in<'a>(
        &'a self,
        connection: &'a mut sqlx::SqliteConnection,
        id: &'a str,
    ) -> StoreFuture<'a, ()> {
        Box::pin(activity::ensure_pair(connection, id))
    }
}
