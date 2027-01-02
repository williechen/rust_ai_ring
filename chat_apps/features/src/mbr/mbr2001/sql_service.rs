//! MBR2001 會員註冊的 SQLite 交易。
use sqlx::SqlitePool;

use crate::common::member_access::AccessError;
use crate::common::web::member_identity::MemberIdentity;

/// 已由入口驗證的註冊資料；密碼只接受雜湊值。
pub(crate) struct NewMember<'a> {
    pub(crate) username: &'a str,
    pub(crate) password_hash: &'a str,
    pub(crate) email: &'a str,
    pub(crate) display_name: &'a str,
}

/// 帳號或 Email 已存在，或資料來源失敗。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SignupError {
    Conflict,
    Unavailable,
}

impl From<sqlx::Error> for SignupError {
    fn from(error: sqlx::Error) -> Self {
        match error {
            sqlx::Error::Database(e) if e.is_unique_violation() => Self::Conflict,
            _ => Self::Unavailable,
        }
    }
}

impl From<AccessError> for SignupError {
    fn from(_: AccessError) -> Self {
        Self::Unavailable
    }
}

/// 在同一交易建立會員與預設角色，並撤銷目前瀏覽器的舊工作階段；
/// 成功註冊不沿用先前帳號或選房。
pub(crate) async fn create(
    pool: &SqlitePool,
    identity: &dyn MemberIdentity,
    member: &NewMember<'_>,
    previous_session: Option<&str>,
) -> Result<(), SignupError> {
    let mut tx = pool.begin().await?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        r#"INSERT INTO mbr_user (id
            ,user_acnt
            ,user_pd
            ,user_email
            ,user_name
            ,user_status
            ,is_init_pd
            ,created_at
            ,updated_at
        ) VALUES (?1,?2,?3,?4,?5,'active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)"#,
    )
    .bind(&id)
    .bind(member.username)
    .bind(member.password_hash)
    .bind(member.email)
    .bind(member.display_name)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO mbr_user_role(user_id,role_id,created_at) VALUES(?1,'member-default',CURRENT_TIMESTAMP)",
    )
    .bind(&id)
    .execute(&mut *tx)
    .await?;
    if let Some(digest) = previous_session {
        identity.revoke_in(&mut tx, digest).await?;
    }
    tx.commit().await?;
    Ok(())
}
