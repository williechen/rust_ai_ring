//! SSO1002 本人密碼與 Email 的 PostgreSQL 交易。
use std::sync::Arc;

use sqlx::{PgPool, Postgres, Transaction};

use crate::common::access::{AdminSessions, Crud, OperationError, Permissions};

/// 本人改密儲存；Session 撤銷與核權使用注入的介面。
pub(crate) struct PgOwnPassword {
    pub(crate) pool: PgPool,
    pub(crate) sessions: Arc<dyn AdminSessions>,
    pub(crate) permissions: Arc<dyn Permissions>,
}

impl PgOwnPassword {
    /// 在指定交易核對本人仍可更新密碼。
    async fn require_update(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        token: &str,
    ) -> Result<(), OperationError> {
        if self
            .permissions
            .allowed_in(tx, token, "/sso/sso1002/index", Crud::Update)
            .await?
        {
            Ok(())
        } else {
            Err(OperationError::Denied)
        }
    }

    /// 重驗有效 Session 與權限，回傳帳號 ID 及目前的密碼雜湊。
    pub(crate) async fn current(&self, token: &str) -> Result<(String, String), OperationError> {
        let mut tx = self.pool.begin().await?;
        // 不能靠前端或先前 GET 的結果授權。
        let row: Option<(String, String, String)> = sqlx::query_as(
            r#"SELECT u.id
                ,u.user_pd
                ,s.credential_fingerprint
            FROM uac_user u
            JOIN uac_login_session s
                ON s.user_id=u.id
            WHERE s.token_hash=$1
                AND s.expires_at>floor(extract(epoch from now()))::bigint
                AND u.user_status='active'"#,
        )
        .bind(token)
        .fetch_optional(&mut *tx)
        .await?;
        let (id, current, fingerprint) = row.ok_or(OperationError::Unauthorized)?;
        if shared::auth::token_digest(&current) != fingerprint {
            return Err(OperationError::Unauthorized);
        }
        self.require_update(&mut tx, token).await?;
        Ok((id, current))
    }

    /// 原密碼與 Session 未變時才更新，並在同一交易撤銷所有工作階段及寫入稽核。
    pub(crate) async fn change(
        &self,
        token: &str,
        id: &str,
        current: &str,
        encoded: &str,
        email: &str,
    ) -> Result<(), OperationError> {
        let mut tx = self.pool.begin().await?;
        let changed = sqlx::query(
            r#"UPDATE uac_user u
                SET user_pd=$1
                    ,user_email=$2
                    ,is_init_pd=FALSE
                    ,updated_at=now()
            WHERE u.id=$3
                AND u.user_pd=$4
                AND u.user_status='active'
                AND EXISTS(
                    SELECT 1
                    FROM uac_login_session s
                    WHERE s.user_id=u.id
                        AND s.token_hash=$5
                        AND s.expires_at>floor(extract(epoch from now()))::bigint
                )"#,
        )
        .bind(encoded)
        .bind(email)
        .bind(id)
        .bind(current)
        .bind(token)
        .execute(&mut *tx)
        .await?;
        if changed.rows_affected() == 0 {
            return Err(OperationError::Unauthorized);
        }
        self.require_update(&mut tx, token).await?;
        self.sessions.revoke_all_in(&mut tx, id).await?;
        crate::common::audit::record(&mut *tx, id, id, "change_own_password", "changed").await?;
        tx.commit().await?;
        Ok(())
    }
}
