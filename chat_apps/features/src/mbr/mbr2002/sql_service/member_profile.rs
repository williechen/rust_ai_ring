use crate::common::member_access::{AccessError, PasswordStatus};
use crate::mbr::mbr2002::api_dto::MemberProfile;
use crate::mbr::mbr2002::api_service::profile::ProfileError;
use crate::mbr::mbr2002::sql_mapper::{ProfileSession, ProfileStore};
use async_trait::async_trait;
use sqlx::{SqliteConnection, SqlitePool};
use std::sync::Arc;

/// 將本人資料更新和交易內身分重驗收斂到 MBR2002 DAO。
pub struct SqliteProfileStore {
    pool: SqlitePool,
    sessions: Arc<dyn ProfileSession>,
}

impl SqliteProfileStore {
    /// 由組裝入口提供資料庫連線池與 SSO2001 交易內身分介面。
    pub fn new(pool: SqlitePool, sessions: Arc<dyn ProfileSession>) -> Self {
        Self { pool, sessions }
    }

    async fn member_for_profile(
        &self,
        connection: &mut SqliteConnection,
        digest: &str,
        action: &str,
    ) -> Result<String, ProfileError> {
        let member = self
            .sessions
            .active_member(connection, digest)
            .await
            .map_err(profile_db_error)?
            .ok_or(ProfileError::Unauthorized)?;
        if !is_allowed(&mut *connection, &member, action)
            .await
            .map_err(profile_db_error)?
        {
            return Err(ProfileError::Forbidden);
        }
        let initial: bool = sqlx::query_scalar("SELECT is_init_pd FROM mbr_user WHERE id=?1")
            .bind(&member)
            .fetch_one(&mut *connection)
            .await
            .map_err(profile_db_error)?;
        if initial {
            return Err(ProfileError::Forbidden);
        }
        Ok(member)
    }
}

fn profile_db_error(error: sqlx::Error) -> ProfileError {
    match error {
        sqlx::Error::Database(database) if database.is_unique_violation() => ProfileError::Conflict,
        _ => ProfileError::Unavailable,
    }
}

#[async_trait]
impl ProfileStore for SqliteProfileStore {
    async fn read_authorized(
        &self,
        digest: &str,
        action: &str,
    ) -> Result<MemberProfile, ProfileError> {
        let mut connection = self.pool.acquire().await.map_err(profile_db_error)?;
        let member = self
            .member_for_profile(&mut connection, digest, action)
            .await?;
        let (display_name, email) =
            sqlx::query_as("SELECT user_name,user_email FROM mbr_user WHERE id=?1")
                .bind(member)
                .fetch_one(&mut *connection)
                .await
                .map_err(profile_db_error)?;
        Ok(MemberProfile {
            display_name,
            email,
        })
    }

    async fn update_checked(
        &self,
        digest: &str,
        action: &str,
        name: &str,
        email: &str,
    ) -> Result<MemberProfile, ProfileError> {
        let mut transaction = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(profile_db_error)?;
        let member = self
            .member_for_profile(&mut transaction, digest, action)
            .await?;
        let result = sqlx::query(
            "UPDATE mbr_user SET user_name=?1,user_email=?2,updated_at=CURRENT_TIMESTAMP WHERE id=?3",
        )
        .bind(name)
        .bind(email)
        .bind(&member)
        .execute(&mut *transaction)
        .await;
        if let Err(error) = result {
            let failure = profile_db_error(error);
            transaction.rollback().await.map_err(profile_db_error)?;
            return Err(failure);
        }
        let (display_name, email) =
            sqlx::query_as("SELECT user_name,user_email FROM mbr_user WHERE id=?1")
                .bind(member)
                .fetch_one(&mut *transaction)
                .await
                .map_err(profile_db_error)?;
        transaction.commit().await.map_err(profile_db_error)?;
        Ok(MemberProfile {
            display_name,
            email,
        })
    }
}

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
