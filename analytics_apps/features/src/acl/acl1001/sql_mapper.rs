pub(super) trait RoleCatalog: Sync {
    async fn list(&self, hash: &str) -> Result<Vec<(String, String, i64)>, sqlx::Error>;
}

pub(crate) type PermissionDefinition = (String, String, String);
pub(crate) trait CatalogReader: Send + Sync {
    fn read_authorized<'a>(
        &'a self,
        digest: &'a str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<Option<Vec<PermissionDefinition>>, ()>>
                + Send
                + 'a,
        >,
    >;
}
