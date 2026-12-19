use super::sql_mapper::{PermissionCatalog, ReadCatalog, ReadRoleGrants};

pub(super) async fn list(
    store: &dyn PermissionCatalog,
    digest: &str,
    idle: i64,
) -> Result<ReadCatalog, ()> {
    store.read_authorized(digest, idle).await
}

pub(super) async fn role_grants(
    store: &dyn PermissionCatalog,
    digest: &str,
    role: &str,
    idle: i64,
) -> Result<ReadRoleGrants, ()> {
    store.read_role_grants_authorized(digest, role, idle).await
}
