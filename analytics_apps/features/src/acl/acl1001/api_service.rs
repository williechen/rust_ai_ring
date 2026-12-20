use super::sql_mapper::RoleCatalog;

pub(super) async fn list_roles(
    dao: &impl RoleCatalog,
    hash: &str,
) -> Result<Vec<(String, String, i64)>, sqlx::Error> {
    dao.list(hash).await
}

/// 完成既有 Read 核權後，以名稱、類型及路徑的文字子字串篩選清單。
pub(super) async fn read_permissions(
    store: &dyn super::sql_mapper::CatalogReader,
    digest: &str,
    keyword: &str,
) -> Result<Option<Vec<super::sql_mapper::PermissionDefinition>>, ()> {
    Ok(store
        .read_authorized(digest)
        .await?
        .map(|rows| filter_catalog(rows, keyword)))
}

/// 以 Unicode 小寫比對，保留資料庫回傳順序。
pub(super) fn filter_catalog(
    mut rows: Vec<super::sql_mapper::PermissionDefinition>,
    keyword: &str,
) -> Vec<super::sql_mapper::PermissionDefinition> {
    let keyword = keyword.trim().to_lowercase();
    if !keyword.is_empty() {
        rows.retain(|(name, kind, path)| {
            [name, kind, path]
                .into_iter()
                .any(|field| field.to_lowercase().contains(&keyword))
        });
    }
    rows
}

pub(super) async fn read_role_grants(
    store: &dyn super::sql_mapper::CatalogReader,
    digest: &str,
    role: &str,
) -> Result<super::sql_mapper::RoleGrantRead, ()> {
    store.read_role_grants(digest, role).await
}
