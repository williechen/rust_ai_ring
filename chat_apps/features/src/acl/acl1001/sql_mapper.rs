pub(super) mod roles;

use async_trait::async_trait;

pub(crate) struct PermissionDefinition {
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) path: String,
}

pub(crate) enum ReadCatalog {
    SignedOut,
    PasswordRequired,
    Denied,
    Visible {
        rows: Vec<PermissionDefinition>,
        idle: i64,
    },
}

pub(crate) enum ReadRoleGrants {
    SignedOut,
    PasswordRequired,
    Denied,
    Missing,
    Visible {
        role: String,
        rows: Vec<PermissionDefinition>,
        idle: i64,
    },
}

pub(crate) enum ReadRoleMembers {
    SignedOut,
    PasswordRequired,
    Denied,
    Missing,
    Visible {
        role: String,
        members: Vec<String>,
        idle: i64,
    },
}

#[async_trait]
pub(crate) trait PermissionCatalog: Send + Sync {
    async fn read_authorized(&self, digest: &str, idle: i64) -> Result<ReadCatalog, ()>;

    async fn read_role_members_authorized(
        &self,
        digest: &str,
        role_id: &str,
        idle: i64,
    ) -> Result<ReadRoleMembers, ()>;

    async fn read_role_grants_authorized(
        &self,
        digest: &str,
        role: &str,
        idle: i64,
    ) -> Result<ReadRoleGrants, ()>;
}
