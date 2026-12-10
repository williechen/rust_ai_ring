use super::api_dto::appearance::{ChangeIdle, IdleSettings};
use super::api_service::appearance::CanonicalPng;
use super::sql_dto::StoredIdleAsset;

pub trait IdleAppearanceStore {
    async fn settings(&self, pet: &str) -> Result<IdleSettings, String>;
    async fn current(&self, pet: &str) -> Result<Option<StoredIdleAsset>, String>;
    async fn commit(
        &self,
        change: &ChangeIdle,
        digest: &str,
        image: &CanonicalPng,
        place: impl FnOnce() -> Result<(), String>,
    ) -> Result<IdleSettings, String>;
}
