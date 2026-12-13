use super::sql_mapper::{CreateRole, RoleCatalog, Roles};

pub(super) async fn list_roles(
    dao: &impl RoleCatalog,
    digest: &str,
    idle: i64,
) -> Result<Roles, sqlx::Error> {
    dao.authorized_list(digest, idle).await
}

pub(super) async fn create_role(
    dao: &impl RoleCatalog,
    digest: &str,
    name: &str,
) -> Result<CreateRole, sqlx::Error> {
    dao.authorized_create(digest, name).await
}
