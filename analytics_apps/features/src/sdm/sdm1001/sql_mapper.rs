use super::api_dto::{Catalog, Error, NewSource};

pub(super) trait SourceStore {
    async fn list_sources(&self, session_hash: &str) -> Result<Catalog, Error>;

    /// Resolve actor and effective Create permission in the same transaction as
    /// inserting the source and its audit. Return the ID and current list permission.
    async fn create_source(
        &self,
        session_hash: &str,
        id: uuid::Uuid,
        input: NewSource,
    ) -> Result<bool, Error>;
}
