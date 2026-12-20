/// 權限定義清單的選填關鍵字，省略時顯示完整清單。
#[derive(serde::Deserialize)]
pub(super) struct CatalogQuery {
    #[serde(default)]
    pub(super) q: String,
}
