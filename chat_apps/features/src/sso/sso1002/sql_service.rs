use super::sql_mapper::{Lookup, PasswordChange, PasswordDao, PasswordOutcome};
use crate::common::admin_access;
use async_trait::async_trait;
use sqlx::SqlitePool;

const PAGE: &str = "/sso/sso1002/index";

pub(crate) struct SqlitePassword(pub(crate) SqlitePool);

/// 改密開始時讀到的本人密碼；計算新密碼雜湊期間不占用交易。
pub(crate) struct SqliteChange {
    tx: Transaction<'static, Sqlite>,
    user: String,
    pool: SqlitePool,
    digest: String,
    hash: String,
}

#[async_trait]
impl PasswordDao for SqlitePassword {
    type Change = SqliteChange;

    async fn begin(&self, digest: &str) -> Result<Lookup<Self::Change>, ()> {
        let mut tx = self.0.begin().await.map_err(|_| ())?;
        map_err(|_| ())?;
        let Some(identity) = admin_access::identity(&mut tx, digest)
            .await
            .map_err(|_| ())?
        else {
            return Ok(Lookup::SignedOut);
        };
        if !admin_access::allows(&mut tx, &identity.id, PAGE, "update")
            .await
            .map_err(|_| ())?
        {
            return Ok(Lookup::Forbidden);
        }
        let hash = sqlx::query_scalar("SELECT user_pd FROM uac_user WHERE id=?")
            .bind(&identity.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| ())?;
        Ok(Lookup::Ready(SqliteChange {
            pool: self.0.clone(),
            digest: digest.to_owned(),
            hash,
        }))
    }
}

#[async_trait]
impl PasswordChange for SqliteChange {
    fn current_hash(&self) -> &str {
        &self.hash
    }

    async fn finish(self, new_hash: &str, email: &str) -> Result<PasswordOutcome, ()> {
        let mut tx = self.pool.begin().await.map_err(|_| ())?;
        // 第一個語句就是帶條件的寫入：工作階段仍有效且密碼未被其他請求改過才生效。
        let changed: Result<Option<String>, sqlx::Error> = sqlx::query_scalar(
            "UPDATE uac_user SET user_pd=?1,user_email=?2,is_init_pd=0,expired_pd_at=NULL,updated_at=CURRENT_TIMESTAMP
            WHERE user_pd=?3 AND user_status='active'
            AND id=(SELECT user_id FROM uac_login_session WHERE token_hash=?4 AND expires_at>unixepoch())
            RETURNING id",
        )
        .bind(new_hash)
        .bind(email)
        .bind(&self.hash)
        .bind(&self.digest)
        .fetch_optional(&mut *tx)
        .await;
        let user = match changed {
            Ok(Some(user)) => user,
            Ok(None) => return Ok(PasswordOutcome::SignedOut),
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                return Ok(PasswordOutcome::EmailTaken);
            }
            Err(_) => return Err(()),
        };
        // 撤權後未提交的改密隨交易回滾。
        if !admin_access::allows(&mut tx, &user, PAGE, "update")
            .await
            .map_err(|_| ())?
        {
            return Ok(PasswordOutcome::Forbidden);
        }
        sqlx::query("DELETE FROM uac_login_attempt WHERE user_id=?")
            .bind(&user)
            .execute(&mut *tx)
            .await
            .map_err(|_| ())?;
        sqlx::query("DELETE FROM uac_login_session WHERE user_id=?")
            .bind(&user)
            .execute(&mut *tx)
            .await
            .map_err(|_| ())?;
        sqlx::query("INSERT INTO chat_action_log(id,action_type,ref_table,ref_id,created_user_id) VALUES(?,'admin-password-changed','uac_user',?,?)")
            .bind(uuid::Uuid::new_v4().to_string()).bind(&user).bind(&user)
            .execute(&mut *tx).await.map_err(|_| ())?;
        tx.commit().await.map_err(|_| ())?;
        Ok(PasswordOutcome::Changed)
    }
}

#[async_trait]
impl super::sql_mapper::PasswordPageDao for SqlitePassword {
    async fn read_and_renew(&self, digest: &str, idle: i64) -> Result<Lookup<i64>, ()> {
        let mut tx = self.0.begin().await.map_err(|_| ())?;
        let Some(identity) = admin_access::identity(&mut tx, digest)
            .await
            .map_err(|_| ())?
        else {
            return Ok(Lookup::SignedOut);
        };
        if !admin_access::allows(&mut tx, &identity.id, PAGE, "update")
            .await
            .map_err(|_| ())?
        {
            return Ok(Lookup::Forbidden);
        }
        tx.commit().await.map_err(|_| ())?;
        let seconds = admin_access::renew(&self.0, digest, idle)
            .await
            .map_err(|_| ())?;
        Ok(Lookup::Ready(seconds))
    }
}
