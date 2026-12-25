use crate::common::member_access::{AccessError, PasswordStatus};
use async_trait::async_trait;
use sqlx::SqlitePool;

pub struct SqlitePasswordStatus(pub SqlitePool);

#[cfg(not(target_arch = "wasm32"))]
/// 在 ROM2001 交易連線內提供會員首次改密狀態。
pub struct SqliteCreateRoomPassword;

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
impl crate::rom::rom2001::sql_mapper::CreateRoomPassword for SqliteCreateRoomPassword {
    async fn requires_change(
        &self,
        connection: &mut sqlx::SqliteConnection,
        member: &str,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
            .bind(member)
            .fetch_one(connection)
            .await
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// 在 ROM2001 交易連線內提供既有會員 Action 核權。
pub struct SqliteCreateRoomAction;

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
impl crate::rom::rom2001::sql_mapper::CreateRoomAction for SqliteCreateRoomAction {
    async fn allowed(
        &self,
        connection: &mut sqlx::SqliteConnection,
        member: &str,
        action: &str,
    ) -> Result<bool, sqlx::Error> {
        is_allowed(connection, member, action).await
    }
}

#[async_trait]
impl PasswordStatus for SqlitePasswordStatus {
    async fn requires_change(&self, member: &str) -> Result<bool, AccessError> {
        requires_password_change(&self.0, member)
            .await
            .map_err(|_| AccessError::Unavailable)
    }
}

pub async fn read(pool: &SqlitePool, member_id: &str) -> Result<(String, String), sqlx::Error> {
    sqlx::query_as(
        r#"SELECT user_name
            ,user_email 
        FROM mbr_user 
        WHERE id=?1"#,
    )
    .bind(member_id)
    .fetch_one(pool)
    .await
}

/// 讀取既有會員是否仍須完成首次密碼修改。
pub async fn requires_password_change(
    pool: &SqlitePool,
    member: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
        .bind(member)
        .fetch_one(pool)
        .await
}

const PERMISSION: &str = r#"SELECT EXISTS(
    SELECT 1
    FROM mbr_perm p
    JOIN mbr_user u
        ON u.id=?1
    WHERE p.id=?2
        AND p.perm_status='active'
        AND u.user_status='active'
        AND NOT EXISTS(
            SELECT 1
            FROM mbr_user_perm x
            WHERE x.user_id=u.id
                AND x.perm_id=p.id
                AND x.perm_filter='deny'
        )
        AND (
            EXISTS(
                SELECT 1
                FROM mbr_user_perm x
                WHERE x.user_id=u.id
                    AND x.perm_id=p.id
                    AND x.perm_filter='allow'
            )
            OR EXISTS(
                SELECT 1
                FROM mbr_user_role ur
                JOIN mbr_role r
                    ON r.id=ur.role_id
                JOIN mbr_role_perm rp
                    ON rp.role_id=r.id
                    AND rp.perm_id=p.id
                WHERE ur.user_id=u.id
                    AND r.role_status='active'
            )
        )
    )"#;

/// 依目前執行器查詢會員操作權限，支援在既有變更交易內重驗。
pub(crate) async fn is_allowed<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Sqlite>,
    user: &str,
    action: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(PERMISSION)
        .bind(user)
        .bind(action)
        .fetch_one(executor)
        .await
}
