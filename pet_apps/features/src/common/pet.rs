//! 各功能共用的寵物識別資料，以及跨功能儲存介面。

/// 前後端與各儲存層共用的寵物基本資料。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(target_arch = "wasm32"), derive(sqlx::FromRow))]
pub struct SavedPet {
    pub id: String,
    pub name: String,
    pub species: String,
}

#[cfg(not(target_arch = "wasm32"))]
mod store {
    use super::SavedPet;
    use std::future::Future;
    use std::pin::Pin;

    /// 可注入的儲存介面回傳型別。
    pub type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

    /// 由 PCM2001 實作，讀取本機主人的寵物基本資料。
    pub trait PetProfiles: Send + Sync {
        fn find<'a>(&'a self, id: &'a str) -> StoreFuture<'a, SavedPet>;
    }

    /// 由 PML2001 實作，在建立寵物的同一交易內補齊基本活動。
    pub trait BaseActivities: Send + Sync {
        fn create_in<'a>(
            &'a self,
            connection: &'a mut sqlx::SqliteConnection,
            id: &'a str,
        ) -> StoreFuture<'a, ()>;
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use store::{BaseActivities, PetProfiles, StoreFuture};

#[cfg(test)]
mod tests {
    use super::SavedPet;
    #[test]
    fn saved_pet_identity_and_name_remain_distinct() {
        let a = SavedPet {
            id: "pet-a".into(),
            name: "第一隻".into(),
            species: "tortoise".into(),
        };
        let mut b = a.clone();
        b.name = "更名".into();
        assert_eq!(a.id, b.id);
        assert_ne!(a.name, b.name);
    }
}
