pub(super) trait RoleCatalog: Sync {
    async fn list(&self, hash: &str) -> Result<Vec<(String, String, i64)>, sqlx::Error>;
}
