//! ACL1001 角色名稱規則與權限定義查詢用例。
use super::api_dto::PermissionDefinition;
use super::sql_mapper::RoleStore;
use crate::common::access::OperationError;

pub(super) async fn list_roles(
    store: &impl RoleStore,
    hash: &str,
) -> Result<Vec<(String, String, i64)>, OperationError> {
    store.list(hash).await
}

/// 角色名稱去除前後空白後為 1 至 80 字，且不含控制字元。
fn role_name(name: &str) -> Result<&str, OperationError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(OperationError::Invalid);
    }
    Ok(name)
}

pub(super) async fn create_role(
    store: &impl RoleStore,
    hash: &str,
    name: &str,
) -> Result<(), OperationError> {
    store.create(hash, role_name(name)?).await
}

pub(super) async fn rename_role(
    store: &impl RoleStore,
    hash: &str,
    from: &str,
    name: &str,
) -> Result<(), OperationError> {
    if from.is_empty() {
        return Err(OperationError::Invalid);
    }
    store.rename(hash, from, role_name(name)?).await
}

/// 完成既有 Read 核權後，以名稱、類型及路徑的文字子字串篩選清單。
pub(super) async fn read_permissions(
    store: &dyn super::sql_mapper::CatalogReader,
    digest: &str,
    keyword: &str,
) -> Result<Option<Vec<PermissionDefinition>>, ()> {
    Ok(store
        .read_authorized(digest)
        .await?
        .map(|rows| filter_catalog(rows, keyword)))
}

/// 以 Unicode 小寫比對，保留資料庫回傳順序。
pub(super) fn filter_catalog(
    mut rows: Vec<PermissionDefinition>,
    keyword: &str,
) -> Vec<PermissionDefinition> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_name_is_trimmed_and_bounded() {
        assert_eq!(role_name(" 稽核員 "), Ok("稽核員"));
        assert!(role_name(&"字".repeat(80)).is_ok());
        for bad in ["", "  ", "稽\n核", &"字".repeat(81)] {
            assert_eq!(role_name(bad), Err(OperationError::Invalid));
        }
    }
}
