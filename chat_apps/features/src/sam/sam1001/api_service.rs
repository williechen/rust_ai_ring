use super::sql_mapper::{RoleCatalog, Roles};

pub(super) async fn list_roles(
    dao: &impl RoleCatalog,
    digest: &str,
    idle: i64,
) -> Result<Roles, sqlx::Error> {
    dao.authorized_list(digest, idle).await
}
