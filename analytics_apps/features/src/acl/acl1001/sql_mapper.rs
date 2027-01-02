//! ACL1001 角色與權限定義的資料介面。
use super::api_dto::{PermissionDefinition, RoleGrantRow};
use crate::common::access::OperationError;

/// 角色清單與名稱維護；寫入前在同一交易重驗帳號、Session 與操作權限。
pub(super) trait RoleStore: Sync {
    /// 角色名稱、狀態與人數；沒有讀取權限時為空清單。
    async fn list(&self, hash: &str) -> Result<Vec<(String, String, i64)>, OperationError>;

    async fn create(&self, hash: &str, name: &str) -> Result<(), OperationError>;

    /// 預設管理員角色不可改名；名稱仍是 `from` 才更新。
    async fn rename(&self, hash: &str, from: &str, name: &str) -> Result<(), OperationError>;
}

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
