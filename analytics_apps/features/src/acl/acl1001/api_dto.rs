use sha2::{Digest, Sha256};

/// 權限定義清單的選填關鍵字，省略時顯示完整清單。
#[derive(serde::Deserialize)]
pub(super) struct CatalogQuery {
    #[serde(default)]
    pub(super) q: String,
}

#[derive(Clone, Copy)]
pub enum Crud {
    Create,
    Read,
    Update,
    Delete,
}

impl Crud {
    pub fn key(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Read => "read",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }
}

pub(crate) fn digest(value: &str) -> String {
    Sha256::digest(value.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
