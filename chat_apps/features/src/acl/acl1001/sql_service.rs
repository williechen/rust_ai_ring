use super::sql_mapper::{
    PermissionCatalog, PermissionDefinition, ReadCatalog, ReadRoleGrants, ReadRoleMembers,
};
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

    async fn authorized_role_members(
        &self,
        digest: &str,
        role_id: &str,
        idle: i64,
    ) -> Result<ReadRoleMembers, sqlx::Error> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let Some(identity) = admin_access::identity(&mut tx, digest).await? else {
            return Ok(ReadRoleMembers::SignedOut);
        };
        if identity.restricted {
            return Ok(ReadRoleMembers::PasswordRequired);
        }
        if !admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/page/roles", "read").await?
            || !may_read_role_members(&mut tx, &identity.id).await?
        {
            return Ok(ReadRoleMembers::Denied);
        }
        let role = sqlx::query_scalar::<_, String>(
            "SELECT role_name FROM uac_role WHERE id=? AND role_status='active'",
        )
        .bind(role_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(role) = role else {
            return Ok(ReadRoleMembers::Missing);
        };
        let members = sqlx::query_scalar(
            "SELECT u.user_acnt FROM uac_user_role ur JOIN uac_user u ON u.id=ur.user_id
             WHERE ur.role_id=? ORDER BY LOWER(u.user_acnt),u.id",
        )
        .bind(role_id)
        .fetch_all(&mut *tx)
        .await?;
        let idle = admin_access::renew(&mut tx, digest, idle).await?;
        tx.commit().await?;
        Ok(ReadRoleMembers::Visible {
            role,
            members,
            idle,
        })
    }

    async fn authorized_role_grants(
        &self,
        digest: &str,
        role: &str,
        idle: i64,
    ) -> Result<ReadRoleGrants, sqlx::Error> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let Some(identity) = admin_access::identity(&mut tx, digest).await? else {
            return Ok(ReadRoleGrants::SignedOut);
        };
        if identity.restricted {
            return Ok(ReadRoleGrants::PasswordRequired);
        }
        if !admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/page/roles", "read").await?
            || !admin_access::allows(&mut tx, &identity.id, super::PERMISSION_PAGE, "read").await?
        {
            return Ok(ReadRoleGrants::Denied);
        }
        let selected: Option<(String, String)> = sqlx::query_as(
            "SELECT id,role_name FROM uac_role WHERE role_name=? AND role_status='active'",
        )
        .bind(role)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((id, role)) = selected else {
            return Ok(ReadRoleGrants::Missing);
        };
        let rows = sqlx::query_as::<_,(String,String,String)>(
            "SELECT a.acl_name,a.acl_category,a.acl_path FROM uac_role_acl g JOIN uac_acl a ON a.id=g.acl_id WHERE g.role_id=? AND a.acl_status='active' ORDER BY a.acl_category,a.acl_path,a.id",
        ).bind(id).fetch_all(&mut *tx).await?.into_iter()
            .map(|(name,kind,path)| PermissionDefinition{name,kind,path}).collect();
        let idle = admin_access::renew(&mut tx, digest, idle).await?;
        tx.commit().await?;
        Ok(ReadRoleGrants::Visible { role, rows, idle })
    }
}

/// 除角色頁 Read 外，名單還需要既有管理清單 Read。
pub(crate) async fn may_read_role_members(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    user: &str,
) -> Result<bool, sqlx::Error> {
    admin_access::allows(tx, user, "/mbr/mbr1001/page", "read").await
}

#[async_trait]
impl PermissionCatalog for SqlitePermissionCatalog {
    async fn read_authorized(&self, digest: &str, idle: i64) -> Result<ReadCatalog, ()> {
        self.authorized_list(digest, idle).await.map_err(|_| ())
    }

    async fn read_role_members_authorized(
        &self,
        digest: &str,
        role_id: &str,
        idle: i64,
    ) -> Result<ReadRoleMembers, ()> {
        self.authorized_role_members(digest, role_id, idle)
            .await
            .map_err(|_| ())
    }

    async fn read_role_grants_authorized(
        &self,
        digest: &str,
        role: &str,
        idle: i64,
    ) -> Result<ReadRoleGrants, ()> {
        self.authorized_role_grants(digest, role, idle)
            .await
            .map_err(|_| ())
    }
}
