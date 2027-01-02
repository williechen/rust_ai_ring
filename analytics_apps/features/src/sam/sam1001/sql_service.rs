//! SAM1001 Session 閒置政策的 PostgreSQL 交易。
use crate::common::access::{AdminSessions, Crud, OperationError, Permissions};

/// 在同一交易重新核對 Session、帳號與權限後更新閒置秒數並寫入稽核。
pub(crate) async fn update_idle_seconds(
    pool: &sqlx::PgPool,
    sessions: &dyn AdminSessions,
    permissions: &dyn Permissions,
    token: &str,
    seconds: i64,
) -> Result<(), OperationError> {
    let mut tx = pool.begin().await?;
    let row: Option<(String, String, String, bool)> = sqlx::query_as(
        r#"SELECT u.id
            ,u.user_pd
            ,s.credential_fingerprint
            ,s.restricted OR u.is_init_pd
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
    let (actor, encoded, fingerprint, restricted) = row.ok_or(OperationError::Unauthorized)?;
    if restricted {
        return Err(OperationError::Denied);
    }
    if shared::auth::token_digest(&encoded) != fingerprint {
        return Err(OperationError::Unauthorized);
    }
    if !permissions
        .allowed_in(&mut tx, token, "/sam/sam1001/index", Crud::Update)
        .await?
    {
        return Err(OperationError::Denied);
    }
    sessions.set_idle_seconds_in(&mut tx, seconds).await?;
    crate::common::audit::record(&mut *tx, &actor, &actor, "set_session_idle", "updated").await?;
    tx.commit().await?;
    Ok(())
}
