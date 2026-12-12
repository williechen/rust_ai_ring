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
        .bind("/roles/index")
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

#[cfg(all(test, feature = "postgres-integration"))]
mod tests {
    use super::*;
    use crate::sso::sso1001::api_router::{bootstrap, login::digest};

    #[sqlx::test(migrations = "./migrations")]
    async fn acl1001_integration_001_roles_follow_current_read_grant(pool: sqlx::PgPool) {
        let id = bootstrap::initialize(&pool, "role-password".into())
            .await
            .unwrap();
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
