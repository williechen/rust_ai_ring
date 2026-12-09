use super::sql_dto::MemberRow;
use super::sql_mapper::{MemberListDao, ReadMembers};
use crate::common::admin_access;
use async_trait::async_trait;
use sqlx::SqlitePool;

pub(crate) struct SqliteMemberList(pub(crate) SqlitePool);

#[async_trait]
impl MemberListDao for SqliteMemberList {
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
        if !admin_access::allows(&mut tx, &identity.id, "/admin/members", "read").await? {
            return Ok(ReadMembers::Forbidden);
        }
        let rows = sqlx::query_as::<_, MemberRow>(
            "SELECT user_acnt AS account,user_name AS display_name,user_status AS status
            FROM mbr_user WHERE instr(lower(user_acnt),lower(?1))>0 OR instr(lower(user_name),lower(?1))>0
            ORDER BY lower(user_acnt),id"
        ).bind(keyword).fetch_all(&mut *tx).await?;
        let seconds = admin_access::renew(&mut tx, digest, idle).await?;
        tx.commit().await?;
        Ok(ReadMembers::Visible(rows, seconds))
    }
}
