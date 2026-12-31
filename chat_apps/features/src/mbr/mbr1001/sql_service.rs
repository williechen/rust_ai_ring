use super::sql_dto::MemberRow;
use super::sql_mapper::{MemberListDao, ReadMembers};
use crate::common::admin_access;
use async_trait::async_trait;
use sqlx::SqlitePool;

pub(crate) struct SqliteMemberList(pub(crate) SqlitePool);

#[async_trait]
impl MemberListDao for SqliteMemberList {
    async fn authorized_roles(
        &self,
        digest: &str,
        id: &str,
        idle: i64,
    ) -> Result<super::sql_mapper::Inspection<(String, Vec<String>)>, ()> {
        self.roles(digest, id, idle).await.map_err(|_| ())
    }

    async fn authorized_detail(
        &self,
        digest: &str,
        id: &str,
        idle: i64,
    ) -> Result<super::sql_mapper::Inspection<super::sql_dto::MemberDetail>, ()> {
        self.detail(digest, id, idle).await.map_err(|_| ())
    }

    async fn authorized_lookup(
        &self,
        digest: &str,
        keyword: &str,
        idle: i64,
    ) -> Result<ReadMembers, ()> {
        self.lookup(digest, keyword, idle).await.map_err(|_| ())
    }
}

impl SqliteMemberList {
    async fn lookup(
        &self,
        digest: &str,
        keyword: &str,
        idle: i64,
    ) -> Result<ReadMembers, sqlx::Error> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let Some(identity) = admin_access::identity(&mut tx, digest).await? else {
            return Ok(ReadMembers::SignedOut);
        };
        if identity.restricted {
            return Ok(ReadMembers::PasswordRequired);
        }
        if !admin_access::allows(&mut tx, &identity.id, "/mbr/mbr1001/index", "read").await? {
            return Ok(ReadMembers::Forbidden);
        }
        let rows = sqlx::query_as::<_, MemberRow>(
            "SELECT id,user_acnt AS account,user_name AS display_name,user_status AS status
            FROM mbr_user WHERE instr(lower(user_acnt),lower(?1))>0 OR instr(lower(user_name),lower(?1))>0
            ORDER BY lower(user_acnt),id"
        ).bind(keyword).fetch_all(&mut *tx).await?;
        let seconds = admin_access::renew(&mut tx, digest, idle).await?;
        tx.commit().await?;
        Ok(ReadMembers::Visible(rows, seconds))
    }
}

impl SqliteMemberList {
    async fn detail(
        &self,
        digest: &str,
        id: &str,
        idle: i64,
    ) -> Result<super::sql_mapper::Inspection<super::sql_dto::MemberDetail>, sqlx::Error> {
        use super::sql_mapper::Inspection;
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let Some(actor) = admin_access::identity(&mut tx, digest).await? else {
            return Ok(Inspection::SignedOut);
        };
        if actor.restricted {
            return Ok(Inspection::PasswordRequired);
        }
        if !admin_access::allows(&mut tx, &actor.id, "/mbr/mbr1001/index", "read").await? {
            return Ok(Inspection::Forbidden);
        }
        let member=sqlx::query_as("SELECT id,user_acnt AS account,user_status AS status,CAST(created_at AS TEXT) AS joined FROM mbr_user WHERE id=?")
            .bind(id).fetch_optional(&mut *tx).await?;
        let Some(member) = member else {
            return Ok(Inspection::Missing);
        };
        let seconds = admin_access::renew(&mut tx, digest, idle).await?;
        tx.commit().await?;
        Ok(Inspection::Visible(member, seconds))
    }
}

impl SqliteMemberList {
    async fn roles(
        &self,
        digest: &str,
        id: &str,
        idle: i64,
    ) -> Result<super::sql_mapper::Inspection<(String, Vec<String>)>, sqlx::Error> {
        use super::sql_mapper::Inspection;
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let Some(actor) = admin_access::identity(&mut tx, digest).await? else {
            return Ok(Inspection::SignedOut);
        };
        if actor.restricted {
            return Ok(Inspection::PasswordRequired);
        }
        if !admin_access::allows(&mut tx, &actor.id, "/mbr/mbr1001/index", "read").await? {
            return Ok(Inspection::Forbidden);
        }
        let account: Option<String> =
            sqlx::query_scalar("SELECT user_acnt FROM mbr_user WHERE id=?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(account) = account else {
            return Ok(Inspection::Missing);
        };
        let roles=sqlx::query_scalar("SELECT r.role_name FROM mbr_user_role ur JOIN mbr_role r ON r.id=ur.role_id WHERE ur.user_id=? AND r.role_status='active' ORDER BY r.role_name,r.id")
          .bind(id).fetch_all(&mut *tx).await?;
        let seconds = admin_access::renew(&mut tx, digest, idle).await?;
        tx.commit().await?;
        Ok(Inspection::Visible((account, roles), seconds))
    }
}
