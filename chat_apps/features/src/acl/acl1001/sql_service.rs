use super::sql_mapper::{PermissionCatalog, PermissionDefinition, ReadCatalog};
use crate::common::admin_access;
use async_trait::async_trait;

pub(crate) struct SqlitePermissionCatalog(pub(crate) sqlx::SqlitePool);
impl SqlitePermissionCatalog {
    async fn authorized_list(&self, digest: &str, idle: i64) -> Result<ReadCatalog, sqlx::Error> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let Some(identity) = admin_access::identity(&mut tx, digest).await? else {
            return Ok(ReadCatalog::SignedOut);
        };
        if identity.restricted {
            return Ok(ReadCatalog::PasswordRequired);
        }
        if !admin_access::allows(&mut tx, &identity.id, super::PERMISSION_PAGE, "read").await? {
            return Ok(ReadCatalog::Denied);
        }
        let rows=sqlx::query_as::<_,(String,String,String)>(
            "SELECT acl_name,acl_category,acl_path FROM uac_acl WHERE acl_status='active' ORDER BY acl_category,acl_path,id"
        ).fetch_all(&mut *tx).await?.into_iter().map(|(name,kind,path)|PermissionDefinition{name,kind,path}).collect();
        let idle = admin_access::renew(&mut tx, digest, idle).await?;
        tx.commit().await?;
        Ok(ReadCatalog::Visible { rows, idle })
    }
}
#[async_trait]
impl PermissionCatalog for SqlitePermissionCatalog {
    async fn read_authorized(&self, digest: &str, idle: i64) -> Result<ReadCatalog, ()> {
        self.authorized_list(digest, idle).await.map_err(|_| ())
    }
}
