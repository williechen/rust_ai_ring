use crate::acl::acl1001::sql_mapper::roles::{CreateRole, RenameRole, RoleCatalog, Roles};

pub(in crate::acl::acl1001) async fn list_roles(
    dao: &impl RoleCatalog,
    digest: &str,
    idle: i64,
) -> Result<Roles, sqlx::Error> {
    dao.authorized_list(digest, idle).await
}

pub(in crate::acl::acl1001) async fn create_role(
    dao: &impl RoleCatalog,
    digest: &str,
    name: &str,
) -> Result<CreateRole, sqlx::Error> {
    dao.authorized_create(digest, name).await
}

pub(in crate::acl::acl1001) async fn rename_role(
    dao: &impl RoleCatalog,
    digest: &str,
    from: &str,
    name: &str,
) -> Result<RenameRole, sqlx::Error> {
    dao.authorized_rename(digest, from, name).await
}
