//! SSO2002 本人密碼的 SQLite 讀寫。
use sqlx::SqlitePool;

use crate::common::member_access::{AccessError, MemberChecks, PASSWORD_ACTION};
use crate::common::web::member_identity::MemberIdentity;

fn unavailable(_: sqlx::Error) -> AccessError {
    AccessError::Unavailable
}

/// 本人是否仍須完成首次密碼修改。
pub(crate) async fn requires_change(
    pool: &SqlitePool,
    checks: &MemberChecks,
    member: &str,
) -> Result<bool, AccessError> {
    let mut connection = pool.acquire().await.map_err(unavailable)?;
    checks
        .passwords
        .requires_change(&mut connection, member)
        .await
        .map_err(unavailable)
}

/// 讀取本人目前的密碼雜湊。
pub(crate) async fn password_hash<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Sqlite>,
    member: &str,
) -> Result<String, AccessError> {
    sqlx::query_scalar("SELECT user_pd FROM mbr_user WHERE id=?1")
        .bind(member)
        .fetch_one(executor)
        .await
        .map_err(unavailable)
}

/// 在同一個 SQLite 交易重驗身分、操作權限與原密碼，更新後撤銷所有工作階段。
pub(crate) async fn change(
    pool: &SqlitePool,
    identity: &dyn MemberIdentity,
    checks: &MemberChecks,
    digest: &str,
    current: &str,
    encoded: &str,
) -> Result<(), AccessError> {
    let mut tx = pool.begin().await.map_err(unavailable)?;
    let member = checks.authorize(&mut tx, digest, PASSWORD_ACTION).await?;
    if password_hash(&mut *tx, &member).await? != current {
        return Err(AccessError::Unauthorized);
    }
    sqlx::query(
        "UPDATE mbr_user SET user_pd=?1,is_init_pd=FALSE,updated_at=CURRENT_TIMESTAMP WHERE id=?2",
    )
    .bind(encoded)
    .bind(&member)
    .execute(&mut *tx)
    .await
    .map_err(unavailable)?;
    identity.revoke_all_in(&mut tx, &member).await?;
    tx.commit().await.map_err(unavailable)
}
