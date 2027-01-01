pub(crate) struct PgRoles(pub(crate) sqlx::PgPool);

impl super::super::sql_mapper::RoleCatalog for PgRoles {
    async fn list(&self, hash: &str) -> Result<Vec<(String, String, i64)>, sqlx::Error> {
        list(&self.0, hash).await
    }
}

pub(crate) async fn list(
    pool: &sqlx::PgPool,
    hash: &str,
) -> Result<Vec<(String, String, i64)>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *tx)
        .await?;
    let allowed: bool = sqlx::query_scalar(super::permissions::PERMISSION_SQL)
        .bind(hash)
        .bind("/acl/acl1001/roles")
        .bind("read")
        .fetch_one(&mut *tx)
        .await?;
    if !allowed {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_,(String,String,i64)>(
        "SELECT r.role_name,r.role_status,COUNT(ur.user_id) FROM uac_role r LEFT JOIN uac_user_role ur ON ur.role_id=r.id GROUP BY r.id ORDER BY r.role_name,r.id"
    ).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(rows)
}

pub(crate) enum CreateRole {
    Created,
    Duplicate,
    Invalid,
    Unauthorized,
    Denied,
}

pub(crate) enum RenameRole {
    Renamed,
    Duplicate,
    Invalid,
    Missing,
    Unauthorized,
    Denied,
}

pub(crate) async fn rename(
    pool: &sqlx::PgPool,
    hash: &str,
    from: &str,
    name: &str,
) -> Result<RenameRole, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let identity: Option<(String, String, String, bool)> = sqlx::query_as(
        "SELECT u.id,u.user_pd,s.credential_fingerprint,s.restricted OR u.is_init_pd
         FROM uac_login_session s JOIN uac_user u ON u.id=s.user_id
         WHERE s.token_hash=$1 AND s.expires_at>floor(extract(epoch FROM now()))::bigint
         AND u.user_status='active'",
    )
    .bind(hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((actor, password, fingerprint, restricted)) = identity else {
        return Ok(RenameRole::Unauthorized);
    };
    if shared::auth::token_digest(&password) != fingerprint {
        return Ok(RenameRole::Unauthorized);
    }
    if restricted {
        return Ok(RenameRole::Denied);
    }
    let allowed: bool = sqlx::query_scalar(super::permissions::PERMISSION_SQL)
        .bind(hash)
        .bind("/acl/acl1001/roles")
        .bind("update")
        .fetch_one(&mut *tx)
        .await?;
    if !allowed {
        return Ok(RenameRole::Denied);
    }
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 80
        || name.chars().any(char::is_control)
        || from.is_empty()
    {
        return Ok(RenameRole::Invalid);
    }
    let role: Option<String> = sqlx::query_scalar("SELECT id FROM uac_role WHERE role_name=$1")
        .bind(from)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(role) = role else {
        return Ok(RenameRole::Missing);
    };
    if role == "analytics-admin" {
        return Ok(RenameRole::Denied);
    }
    let duplicate: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM uac_role WHERE lower(role_name)=lower($1) AND id<>$2)",
    )
    .bind(name)
    .bind(&role)
    .fetch_one(&mut *tx)
    .await?;
    if duplicate {
        return Ok(RenameRole::Duplicate);
    }
    // 名稱仍是讀到的值才更新；同時改名或撞名由條件與唯一索引判定。
    let renamed = sqlx::query(
        "UPDATE uac_role SET role_name=$1,updated_at=now() WHERE id=$2 AND role_name=$3",
    )
    .bind(name)
    .bind(&role)
    .bind(from)
    .execute(&mut *tx)
    .await;
    match renamed {
        Ok(done) if done.rows_affected() == 0 => return Ok(RenameRole::Missing),
        Ok(_) => (),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Ok(RenameRole::Duplicate);
        }
        Err(error) => return Err(error),
    }
    crate::common::audit::record(&mut *tx, &actor, &role, "rename_role", "renamed").await?;
    tx.commit().await?;
    Ok(RenameRole::Renamed)
}

pub(crate) async fn create(
    pool: &sqlx::PgPool,
    hash: &str,
    name: &str,
) -> Result<CreateRole, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let identity: Option<(String, String, String, bool)> = sqlx::query_as(
        "SELECT u.id,u.user_pd,s.credential_fingerprint,s.restricted OR u.is_init_pd
         FROM uac_login_session s JOIN uac_user u ON u.id=s.user_id
         WHERE s.token_hash=$1 AND s.expires_at>floor(extract(epoch FROM now()))::bigint
         AND u.user_status='active'",
    )
    .bind(hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((actor, password, fingerprint, restricted)) = identity else {
        return Ok(CreateRole::Unauthorized);
    };
    if shared::auth::token_digest(&password) != fingerprint {
        return Ok(CreateRole::Unauthorized);
    }
    if restricted {
        return Ok(CreateRole::Denied);
    }
    let allowed: bool = sqlx::query_scalar(super::permissions::PERMISSION_SQL)
        .bind(hash)
        .bind("/acl/acl1001/roles")
        .bind("create")
        .fetch_one(&mut *tx)
        .await?;
    if !allowed {
        return Ok(CreateRole::Denied);
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Ok(CreateRole::Invalid);
    }
    let role_id = uuid::Uuid::new_v4().to_string();
    let result = sqlx::query(
        "INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at)
         VALUES($1,$2,'active',now(),now()) ON CONFLICT DO NOTHING",
    )
    .bind(&role_id)
    .bind(name)
    .execute(&mut *tx)
    .await?;
    if result.rows_affected() == 0 {
        return Ok(CreateRole::Duplicate);
    }
    crate::common::audit::record(&mut *tx, &actor, &role_id, "create_role", "created").await?;
    tx.commit().await?;
    Ok(CreateRole::Created)
}

#[cfg(all(test, feature = "postgres-integration"))]
mod tests {
    use super::*;
    use crate::sso::sso1001::api_router::bootstrap;
    use shared::auth::token_digest as digest;

    #[sqlx::test(migrations = "./migrations")]
    async fn acl1001_integration_001_roles_follow_current_read_grant(pool: sqlx::PgPool) {
        let id = bootstrap::ensure_default(&pool).await.unwrap();
        sqlx::query("UPDATE uac_user SET is_init_pd=FALSE WHERE id=$1")
            .bind(&id)
            .execute(&pool)
            .await
            .unwrap();
        let password: String = sqlx::query_scalar("SELECT user_pd FROM uac_user WHERE id=$1")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
        let raw = "d".repeat(64);
        let hash = digest(&raw);
        sqlx::query("INSERT INTO uac_login_session(token_hash,user_id,credential_fingerprint,restricted,expires_at) VALUES($1,$2,$3,FALSE,floor(extract(epoch from now()))::bigint+1800)")
            .bind(&hash).bind(&id).bind(digest(&password)).execute(&pool).await.unwrap();
        let rows = list(&pool, &hash).await.unwrap();
        assert!(
            rows.iter()
                .any(|(name, status, count)| name == "system_admin"
                    && status == "active"
                    && *count == 1)
        );
        sqlx::query("DELETE FROM uac_role_acl WHERE role_id='analytics-admin' AND acl_id='analytics-roles-read'")
            .execute(&pool).await.unwrap();
        assert!(list(&pool, &hash).await.unwrap().is_empty());
    }
}
