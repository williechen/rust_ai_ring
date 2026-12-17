use super::sql_mapper::{PermissionCatalog, ReadCatalog};

pub(super) async fn list(
    store: &dyn PermissionCatalog,
    digest: &str,
    idle: i64,
) -> Result<ReadCatalog, ()> {
    store.read_authorized(digest, idle).await
}
