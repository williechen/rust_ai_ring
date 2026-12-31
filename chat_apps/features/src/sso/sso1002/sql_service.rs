use super::sql_mapper::{ChangeTransaction, Lookup, PasswordDao, PasswordOutcome};
use crate::common::admin_access;
use async_trait::async_trait;
use sqlx::{Sqlite, SqlitePool, Transaction};

pub(crate) struct SqlitePassword(pub(crate) SqlitePool);

pub(crate) struct SqliteChange {
    tx: Transaction<'static, Sqlite>,
    user: String,
    hash: String,
}

#[async_trait]
impl PasswordDao for SqlitePassword {
    type Change = SqliteChange;

    async fn begin(&self, digest: &str) -> Result<Lookup<Self::Change>, ()> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await.map_err(|_| ())?;
        let Some(identity) = admin_access::identity(&mut tx, digest)
            .await
            .map_err(|_| ())?
        else {
            return Ok(Lookup::SignedOut);
        };
        if !admin_access::allows(&mut tx, &identity.id, "/sso/sso1002/index", "update")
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
            tx,
            user: identity.id,
            hash,
        }))
    }
}

#[async_trait]
impl ChangeTransaction for SqliteChange {
    fn current_hash(&self) -> &str {
        &self.hash
    }

    async fn finish(mut self, new_hash: &str, email: &str) -> Result<PasswordOutcome, ()> {
        let taken: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM uac_user WHERE lower(user_email)=lower(?) AND id<>?)",
        )
        .bind(email)
        .bind(&self.user)
        .fetch_one(&mut *self.tx)
        .await
        .map_err(|_| ())?;
        if taken {
            return Ok(PasswordOutcome::EmailTaken);
        }
        sqlx::query("UPDATE uac_user SET user_pd=?,user_email=?,is_init_pd=0,expired_pd_at=NULL,updated_at=CURRENT_TIMESTAMP WHERE id=?")
            .bind(new_hash).bind(email).bind(&self.user).execute(&mut *self.tx).await.map_err(|_| ())?;
        sqlx::query("DELETE FROM uac_login_attempt WHERE user_id=?")
            .bind(&self.user)
            .execute(&mut *self.tx)
            .await
            .map_err(|_| ())?;
        sqlx::query("DELETE FROM uac_login_session WHERE user_id=?")
            .bind(&self.user)
            .execute(&mut *self.tx)
            .await
            .map_err(|_| ())?;
        sqlx::query("INSERT INTO chat_action_log(id,action_type,ref_table,ref_id,created_user_id) VALUES(?,'admin-password-changed','uac_user',?,?)")
            .bind(uuid::Uuid::new_v4().to_string()).bind(&self.user).bind(&self.user)
            .execute(&mut *self.tx).await.map_err(|_| ())?;
        self.tx.commit().await.map_err(|_| ())?;
        Ok(PasswordOutcome::Changed)
    }
}

#[async_trait]
impl super::sql_mapper::PasswordPageDao for SqlitePassword {
    async fn read_and_renew(&self, digest: &str, idle: i64) -> Result<Lookup<i64>, ()> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await.map_err(|_| ())?;
        let Some(identity) = admin_access::identity(&mut tx, digest)
            .await
            .map_err(|_| ())?
        else {
            return Ok(Lookup::SignedOut);
        };
        if !admin_access::allows(&mut tx, &identity.id, "/sso/sso1002/index", "update")
            .await
            .map_err(|_| ())?
        {
            return Ok(Lookup::Forbidden);
        }
        let seconds = admin_access::renew(&mut tx, digest, idle)
            .await
            .map_err(|_| ())?;
        tx.commit().await.map_err(|_| ())?;
        Ok(Lookup::Ready(seconds))
    }
}
