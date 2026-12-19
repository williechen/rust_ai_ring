pub(super) trait RoleCatalog: Sync {
    async fn list(&self, hash: &str) -> Result<Vec<(String, String, i64)>, sqlx::Error>;
}

pub(crate) type PermissionDefinition = (String, String, String);

pub(crate) type RoleGrantRow = (String, String, String, String);

pub(crate) enum RoleGrantRead {
    Denied,
    Missing,
    Visible {
        role: String,
        rows: Vec<RoleGrantRow>,
    },
}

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

    fn read_role_grants<'a>(
        &'a self,
        digest: &'a str,
        role: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<RoleGrantRead, ()>> + Send + 'a>>;
}
