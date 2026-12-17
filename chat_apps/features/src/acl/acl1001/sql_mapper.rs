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
#[async_trait]
pub(crate) trait PermissionCatalog: Send + Sync {
    async fn read_authorized(&self, digest: &str, idle: i64) -> Result<ReadCatalog, ()>;
}
