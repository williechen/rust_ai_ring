use super::sql_mapper::RoleCatalog;

pub(super) async fn list_roles(
    dao: &impl RoleCatalog,
    hash: &str,
) -> Result<Vec<(String, String, i64)>, sqlx::Error> {
    dao.list(hash).await
}

pub(super) async fn read_permissions(
    store: &dyn super::sql_mapper::CatalogReader,
    digest: &str,
) -> Result<Option<Vec<super::sql_mapper::PermissionDefinition>>, ()> {
    store.read_authorized(digest).await
}

pub(super) async fn read_role_grants(
    store: &dyn super::sql_mapper::CatalogReader,
    digest: &str,
    role: &str,
) -> Result<super::sql_mapper::RoleGrantRead, ()> {
    store.read_role_grants(digest, role).await
}
