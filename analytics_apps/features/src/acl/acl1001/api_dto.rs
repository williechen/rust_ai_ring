/// 權限定義清單的選填關鍵字，省略時顯示完整清單。
#[derive(serde::Deserialize)]
pub(super) struct CatalogQuery {
    #[serde(default)]
    pub(super) q: String,
}

/// 權限定義的名稱、類型與路徑。
pub(crate) type PermissionDefinition = (String, String, String);

/// 角色授權的名稱、類型、路徑與狀態。
pub(crate) type RoleGrantRow = (String, String, String, String);
