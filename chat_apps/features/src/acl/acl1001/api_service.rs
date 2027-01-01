pub(super) mod roles;

use super::sql_mapper::{PermissionCatalog, ReadCatalog, ReadRoleGrants};

/// 完成既有 Read 核權後，以名稱、類型及路徑的文字子字串篩選清單。
pub(super) async fn list(
    store: &dyn PermissionCatalog,
    digest: &str,
    idle: i64,
    keyword: &str,
) -> Result<ReadCatalog, ()> {
    match store.read_authorized(digest, idle).await? {
        ReadCatalog::Visible { rows, idle } => Ok(ReadCatalog::Visible {
            rows: filter_catalog(rows, keyword),
            idle,
        }),
        outcome => Ok(outcome),
    }
}

/// 以 Unicode 小寫比對，保留資料庫回傳順序。
pub(super) fn filter_catalog(
    mut rows: Vec<super::sql_mapper::PermissionDefinition>,
    keyword: &str,
) -> Vec<super::sql_mapper::PermissionDefinition> {
    let keyword = keyword.trim().to_lowercase();
    if !keyword.is_empty() {
        rows.retain(|row| {
            [&row.name, &row.kind, &row.path]
                .into_iter()
                .any(|field| field.to_lowercase().contains(&keyword))
        });
    }
    rows
}

pub(super) async fn role_grants(
    store: &dyn PermissionCatalog,
    digest: &str,
    role: &str,
    idle: i64,
) -> Result<ReadRoleGrants, ()> {
    store.read_role_grants_authorized(digest, role, idle).await
}

pub(super) async fn role_members(
    store: &dyn PermissionCatalog,
    digest: &str,
    role_id: &str,
    idle: i64,
) -> Result<super::sql_mapper::ReadRoleMembers, ()> {
    store
        .read_role_members_authorized(digest, role_id, idle)
        .await
}
