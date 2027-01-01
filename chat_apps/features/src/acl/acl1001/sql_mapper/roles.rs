use async_trait::async_trait;

pub(in crate::acl::acl1001) enum Roles {
    SignedOut,
    PasswordRequired,
    Forbidden,
    Visible(
        Vec<(String, String, i64, String)>,
        i64,
        bool,
        bool,
        bool,
        bool,
    ),
}

pub(in crate::acl::acl1001) enum CreateRole {
    SignedOut,
    Forbidden,
    Invalid,
    Duplicate,
    Created,
}

pub(in crate::acl::acl1001) enum RenameRole {
    SignedOut,
    Forbidden,
    Invalid,
    Missing,
    Duplicate,
    Renamed,
}

#[async_trait]
pub(in crate::acl::acl1001) trait RoleCatalog: Sync {
    async fn authorized_list(&self, digest: &str, idle: i64) -> Result<Roles, sqlx::Error>;
    async fn authorized_create(&self, digest: &str, name: &str) -> Result<CreateRole, sqlx::Error>;
    async fn authorized_rename(
        &self,
        digest: &str,
        from: &str,
        name: &str,
    ) -> Result<RenameRole, sqlx::Error>;
}
