//! 組裝 PCM2001 寵物資料與 PML2001 活動的儲存入口。
use crate::common::pet::PetProfiles;
use crate::pcm::pcm2001::api_router::store::PetStore;
use crate::pcm::pcm2001::sql_service::names::SqlitePetNames;
use crate::pml::pml2001::sql_service::store::{ActivityStore, SqliteBaseActivities};
use std::sync::Arc;

fn names(pool: sqlx::SqlitePool) -> SqlitePetNames {
    SqlitePetNames {
        pool,
        activities: Arc::new(SqliteBaseActivities),
    }
}

/// 寵物基本資料入口；建立時由 PML2001 補齊基本活動。
pub fn pet_store(pool: sqlx::SqlitePool) -> PetStore {
    PetStore::new(names(pool))
}

/// 活動入口；寵物基本資料由 PCM2001 提供。
pub fn activity_store(pool: sqlx::SqlitePool) -> ActivityStore {
    ActivityStore::new(pool.clone(), Arc::new(names(pool)))
}

/// 供對話等功能讀取的寵物基本資料。
pub(crate) fn pet_profiles(pool: sqlx::SqlitePool) -> Arc<dyn PetProfiles> {
    Arc::new(names(pool))
}
