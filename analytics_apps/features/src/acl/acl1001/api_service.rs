use super::sql_mapper::RoleCatalog;

/// 由 ACL1001 判定檢視者報表的有效 Read；路徑不外露給呼叫功能。
#[derive(Clone, Copy)]
pub(crate) enum ReportRead {
    Summary,
    Chat,
    Pet,
}

/// 跨功能核權 Port。實作必須沿呼叫方同一交易快照查詢。
pub(crate) trait PermissionReadPort {
    async fn can_read_accounts(&mut self, token_hash: &str) -> Result<bool, ()>;

    async fn can_read_report(&mut self, viewer_id: &str, report: ReportRead) -> Result<bool, ()>;
}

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
