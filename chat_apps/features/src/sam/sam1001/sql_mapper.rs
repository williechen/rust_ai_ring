use async_trait::async_trait;

pub(super) enum Roles {
    SignedOut,
    PasswordRequired,
    Forbidden,
    Visible(Vec<(String, String, i64)>, i64),
}

#[async_trait]
pub(super) trait RoleCatalog: Sync {
    async fn authorized_list(&self, digest: &str, idle: i64) -> Result<Roles, sqlx::Error>;
}
