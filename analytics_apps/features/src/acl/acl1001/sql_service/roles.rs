//! 角色清單與名稱維護的 PostgreSQL 交易。
use super::permissions::allowed;
use crate::acl::acl1001::sql_mapper::RoleStore;
use crate::common::access::{Crud, OperationError};
use sqlx::{Postgres, Transaction};

const ROLE_PAGE: &str = "/acl/acl1001/roles";

pub(crate) struct PgRoles(pub(crate) sqlx::PgPool);

impl PgRoles {
    /// 開始寫入交易，重驗帳號、Session 與操作權限後回傳操作者。
    async fn authorized(
        &self,
        hash: &str,
        operation: Crud,
    ) -> Result<(Transaction<'static, Postgres>, String), OperationError> {
        let mut tx = self.0.begin().await?;
        let identity: Option<(String, String, String, bool)> = sqlx::query_as(
            "SELECT u.id,u.user_pd,s.credential_fingerprint,s.restricted OR u.is_init_pd
             FROM uac_login_session s JOIN uac_user u ON u.id=s.user_id
             WHERE s.token_hash=$1 AND s.expires_at>floor(extract(epoch FROM now()))::bigint
             AND u.user_status='active'",
        )
        .bind(hash)
        .fetch_optional(&mut *tx)
        .await?;
        let (actor, password, fingerprint, restricted) =
            identity.ok_or(OperationError::Unauthorized)?;
        if shared::auth::token_digest(&password) != fingerprint {
            return Err(OperationError::Unauthorized);
        }
        if restricted || !allowed(&mut *tx, hash, ROLE_PAGE, operation).await? {
            return Err(OperationError::Denied);
        }
        Ok((tx, actor))
    }
}

impl RoleStore for PgRoles {
    async fn list(&self, hash: &str) -> Result<Vec<(String, String, i64)>, OperationError> {
        let mut tx = self.0.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await?;
        if !allowed(&mut *tx, hash, ROLE_PAGE, Crud::Read).await? {
            return Ok(Vec::new());
        }
        let rows = sqlx::query_as(
            "SELECT r.role_name,r.role_status,COUNT(ur.user_id) FROM uac_role r LEFT JOIN uac_user_role ur ON ur.role_id=r.id GROUP BY r.id ORDER BY r.role_name,r.id",
        )
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(rows)
    }

    async fn create(&self, hash: &str, name: &str) -> Result<(), OperationError> {
        let (mut tx, actor) = self.authorized(hash, Crud::Create).await?;
        let role = uuid::Uuid::new_v4().to_string();
        let created = sqlx::query(
            "INSERT INTO uac_role(id,role_name,role_status,created_at,updated_at)
             VALUES($1,$2,'active',now(),now()) ON CONFLICT DO NOTHING",
        )
        .bind(&role)
        .bind(name)
        .execute(&mut *tx)
        .await?;
        if created.rows_affected() == 0 {
            return Err(OperationError::Conflict);
        }
        crate::common::audit::record(&mut *tx, &actor, &role, "create_role", "created").await?;
        tx.commit().await?;
        Ok(())
    }

    async fn rename(&self, hash: &str, from: &str, name: &str) -> Result<(), OperationError> {
        let (mut tx, actor) = self.authorized(hash, Crud::Update).await?;
        let role: String = sqlx::query_scalar("SELECT id FROM uac_role WHERE role_name=$1")
            .bind(from)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(OperationError::NotFound)?;
        if role == "analytics-admin" {
            return Err(OperationError::Denied);
        }
        let duplicate: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM uac_role WHERE lower(role_name)=lower($1) AND id<>$2)",
        )
        .bind(name)
        .bind(&role)
        .fetch_one(&mut *tx)
        .await?;
        if duplicate {
            return Err(OperationError::Conflict);
        }
        // 名稱仍是讀到的值才更新；同時改名或撞名由條件與唯一索引判定。
        let renamed = sqlx::query(
            "UPDATE uac_role SET role_name=$1,updated_at=now() WHERE id=$2 AND role_name=$3",
        )
        .bind(name)
        .bind(&role)
        .bind(from)
        .execute(&mut *tx)
        .await?;
        if renamed.rows_affected() == 0 {
            return Err(OperationError::NotFound);
        }
        crate::common::audit::record(&mut *tx, &actor, &role, "rename_role", "renamed").await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(all(test, feature = "postgres-integration"))]
mod tests {
    use super::*;
    use crate::sso::sso1001::api_service::bootstrap;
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
        let rows = PgRoles(pool.clone()).list(&hash).await.unwrap();
        assert!(
            rows.iter()
                .any(|(name, status, count)| name == "system_admin"
                    && status == "active"
                    && *count == 1)
        );
        sqlx::query("DELETE FROM uac_role_acl WHERE role_id='analytics-admin' AND acl_id='analytics-roles-read'")
            .execute(&pool).await.unwrap();
        assert!(PgRoles(pool.clone()).list(&hash).await.unwrap().is_empty());
    }
}
