use super::sql_mapper::RoleCatalog;

pub(super) async fn list_roles(
    dao: &impl RoleCatalog,
    hash: &str,
) -> Result<Vec<(String, String, i64)>, sqlx::Error> {
    dao.list(hash).await
}
