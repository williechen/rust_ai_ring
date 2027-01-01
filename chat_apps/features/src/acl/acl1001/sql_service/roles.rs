use crate::acl::acl1001::sql_mapper::roles::{CreateRole, RenameRole, RoleCatalog, Roles};
use crate::common::admin_access;
use async_trait::async_trait;

pub(in crate::acl::acl1001) struct SqliteRoles(pub(in crate::acl::acl1001) sqlx::SqlitePool);

#[async_trait]
impl RoleCatalog for SqliteRoles {
    async fn authorized_list(&self, digest: &str, idle: i64) -> Result<Roles, sqlx::Error> {
        list_roles(&self.0, digest, idle).await
    }
    async fn authorized_create(&self, digest: &str, name: &str) -> Result<CreateRole, sqlx::Error> {
        create_role(&self.0, digest, name).await
    }
    async fn authorized_rename(
        &self,
        digest: &str,
        from: &str,
        name: &str,
    ) -> Result<RenameRole, sqlx::Error> {
        rename_role(&self.0, digest, from, name).await
    }
}

pub(in crate::acl::acl1001) async fn list_roles(
    pool: &sqlx::SqlitePool,
    digest: &str,
    idle: i64,
) -> Result<Roles, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let Some(identity) = admin_access::identity(&mut tx, digest).await? else {
        return Ok(Roles::SignedOut);
    };
    if identity.restricted {
        return Ok(Roles::PasswordRequired);
    }
    if !admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/roles", "read").await? {
        return Ok(Roles::Forbidden);
    }
    let rows = sqlx::query_as::<_, (String, String, i64, String)>(
        "SELECT r.role_name,r.role_status,COUNT(ur.user_id),r.id FROM uac_role r LEFT JOIN uac_user_role ur ON ur.role_id=r.id GROUP BY r.id ORDER BY r.role_name,r.id"
    ).fetch_all(&mut *tx).await?;
    let can_create =
        admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/roles", "create").await?;
    let can_update =
        admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/roles", "update").await?;
    let can_read_permissions =
        admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/index", "read").await?;
    let can_read_members = super::may_read_role_members(&mut tx, &identity.id).await?;
    tx.commit().await?;
    let seconds = admin_access::renew(pool, digest, idle).await?;
    Ok(Roles::Visible(
        rows,
        seconds,
        can_create,
        can_update,
        can_read_permissions,
        can_read_members,
    ))
}

pub(in crate::acl::acl1001) async fn rename_role(
    pool: &sqlx::SqlitePool,
    digest: &str,
    from: &str,
    name: &str,
) -> Result<RenameRole, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let Some(identity) = admin_access::identity(&mut tx, digest).await? else {
        return Ok(RenameRole::SignedOut);
    };
    if identity.restricted
        || !admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/roles", "update").await?
    {
        return Ok(RenameRole::Forbidden);
    }
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 80
        || name.chars().any(char::is_control)
        || from.is_empty()
    {
        return Ok(RenameRole::Invalid);
    }
    let role: Option<String> = sqlx::query_scalar("SELECT id FROM uac_role WHERE role_name=?")
        .bind(from)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(role) = role else {
        return Ok(RenameRole::Missing);
    };
    if role == "chat-admin" {
        return Ok(RenameRole::Forbidden);
    }
    let duplicate: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM uac_role WHERE lower(role_name)=lower(?) AND id<>?)",
    )
    .bind(name)
    .bind(&role)
    .fetch_one(&mut *tx)
    .await?;
    if duplicate {
        return Ok(RenameRole::Duplicate);
    }
    sqlx::query("UPDATE uac_role SET role_name=?,updated_at=CURRENT_TIMESTAMP WHERE id=?")
        .bind(name)
        .bind(&role)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(RenameRole::Renamed)
}

pub(in crate::acl::acl1001) async fn create_role(
    pool: &sqlx::SqlitePool,
    digest: &str,
    name: &str,
) -> Result<CreateRole, sqlx::Error> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let Some(identity) = admin_access::identity(&mut tx, digest).await? else {
        return Ok(CreateRole::SignedOut);
    };
    if identity.restricted
        || !admin_access::allows(&mut tx, &identity.id, "/acl/acl1001/roles", "create").await?
    {
        return Ok(CreateRole::Forbidden);
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Ok(CreateRole::Invalid);
    }
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM uac_role WHERE lower(role_name)=lower(?))")
            .bind(name)
            .fetch_one(&mut *tx)
            .await?;
    if exists {
        return Ok(CreateRole::Duplicate);
    }
    sqlx::query("INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at) VALUES(?,?,'active',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
        .bind(uuid::Uuid::new_v4().to_string()).bind(name).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(CreateRole::Created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sso::sso1001::{api_service, sql_service::SqliteAdminAuth};

    #[sqlx::test(migrations = "./migrations")]
    async fn sam1001_integration_001_roles_require_current_grant_and_show_real_memberships(
        pool: sqlx::SqlitePool,
    ) {
        api_service::initialize(&SqliteAdminAuth(pool.clone()))
            .await
            .unwrap();
        let id: String = sqlx::query_scalar("SELECT id FROM uac_user WHERE user_acnt='admin'")
            .fetch_one(&pool)
            .await
            .unwrap();
        let raw = "c".repeat(64);
        let hash = shared::auth::token_digest(&raw);
        sqlx::query("UPDATE uac_user SET is_init_pd=0 WHERE id=?")
            .bind(&id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO uac_login_session(id,user_id,token_hash,restricted,expires_at) VALUES('role-session',?,?,0,unixepoch()+1800)")
            .bind(&id).bind(&hash).execute(&pool).await.unwrap();
        let Roles::Visible(rows, _, _, _, _, _) = list_roles(&pool, &hash, 1800).await.unwrap()
        else {
            panic!("管理員應可讀取角色");
        };
        assert!(
            rows.iter().any(|(name, status, count, _)| name == "管理員"
                && status == "active"
                && *count == 1)
        );
        sqlx::query("DELETE FROM uac_role_acl WHERE role_id='chat-admin' AND acl_id='chat-admin-roles-read'")
            .execute(&pool).await.unwrap();
        assert!(matches!(
            list_roles(&pool, &hash, 1800).await.unwrap(),
            Roles::Forbidden
        ));
        assert!(matches!(
            list_roles(&pool, "0", 1800).await.unwrap(),
            Roles::SignedOut
        ));
    }
}
