use super::api_dto::{
    Catalog, Error, NewSource, RegistrationAudit, RegistrationAuditEntry, Source,
};
use super::sql_dto::SourceRow;
use super::sql_mapper::SourceStore;
use crate::common::access::{Crud, Permissions};
use sqlx::{PgPool, Postgres, Transaction};

#[derive(Clone)]
pub(super) struct PgSources {
    pub(super) pool: PgPool,
    pub(super) permissions: std::sync::Arc<dyn Permissions>,
}

impl PgSources {
    /// 在同一交易快照內核對來源管理頁的操作權限。
    async fn permit(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        hash: &str,
        operation: Crud,
    ) -> Result<bool, Error> {
        self.permissions
            .allowed_in(tx, hash, super::PAGE_PATH, operation)
            .await
            .map_err(|_| Error::Unavailable)
    }
}

async fn context(tx: &mut Transaction<'_, Postgres>, session_hash: &str) -> Result<String, Error> {
    // 身分、權限與來源可見範圍在同一個 PostgreSQL 快照判斷，不鎖定帳號或工作階段。
    let row: Option<(String, String, String, bool)> = sqlx::query_as(
        r#"SELECT u.id
            , u.user_pd
            , s.credential_fingerprint
            , s.restricted OR u.is_init_pd
        FROM uac_login_session s
        JOIN uac_user u 
            ON u.id = s.user_id
        WHERE s.token_hash = $1 
            AND u.user_status = 'active'
            AND s.expires_at > floor(extract(epoch FROM now()))::bigint"#,
    )
    .bind(session_hash)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| Error::Unavailable)?;
    let (actor, password, fingerprint, restricted) = row.ok_or(Error::Unauthorized)?;
    if shared::auth::token_digest(&password) != fingerprint {
        return Err(Error::Unauthorized);
    }
    if restricted {
        return Err(Error::Denied);
    }
    Ok(actor)
}

async fn begin(pool: &PgPool) -> Result<Transaction<'_, Postgres>, Error> {
    let mut tx = pool.begin().await.map_err(|_| Error::Unavailable)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *tx)
        .await
        .map_err(|_| Error::Unavailable)?;
    Ok(tx)
}

impl SourceStore for PgSources {
    async fn list_sources(&self, hash: &str) -> Result<Catalog, Error> {
        let mut tx = begin(&self.pool).await?;
        let actor = context(&mut tx, hash).await?;
        if !self.permit(&mut tx, hash, Crud::Read).await? {
            return Err(Error::Denied);
        }
        let all = self.permit(&mut tx, hash, Crud::ReadAll).await?;
        let can_register = self.permit(&mut tx, hash, Crud::Create).await?;
        let sources = sqlx::query_as::<_, SourceRow>(
            r#"SELECT s.source_id::text AS id, s.display_name, s.source_code, u.user_acnt AS registrant
               FROM service_source s
               JOIN uac_user u ON u.id = s.owner_id
               WHERE ($2 OR s.owner_id = $1)
               ORDER BY s.source_code, s.owner_id, s.source_id"#,
        )
        .bind(actor)
        .bind(all)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| Error::Unavailable)?;
        let sources = sources
            .into_iter()
            .map(|row| {
                Ok(Source {
                    id: row.id.parse().map_err(|_| Error::Unavailable)?,
                    name: row.display_name,
                    code: row.source_code,
                    registrant: row.registrant,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(Catalog {
            sources,
            can_register,
        })
    }

    async fn read_registration_audit(
        &self,
        hash: &str,
        id: uuid::Uuid,
    ) -> Result<RegistrationAudit, Error> {
        let mut tx = begin(&self.pool).await?;
        let actor = context(&mut tx, hash).await?;
        if !self.permit(&mut tx, hash, Crud::Read).await? {
            return Err(Error::Denied);
        }
        let all = self.permit(&mut tx, hash, Crud::ReadAll).await?;
        let id = id.to_string();
        let source_name = sqlx::query_scalar::<_, String>(
            "SELECT display_name FROM service_source WHERE source_id=CAST($1 AS uuid) AND ($2 OR owner_id=$3)",
        )
        .bind(&id)
        .bind(all)
        .bind(actor)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| Error::Unavailable)?
        .ok_or(Error::Missing)?;
        let entries = sqlx::query_as::<_, RegistrationAuditEntry>(
            r#"SELECT COALESCE(u.user_acnt, '未知帳號') AS actor,
                      to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS occurred_at_utc,
                      a.result
               FROM analytics_account_audit a LEFT JOIN uac_user u ON u.id=a.actor_id
               WHERE a.target_id=$1 AND a.action='register_source'
               ORDER BY a.created_at DESC, a.id"#,
        )
        .bind(&id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(RegistrationAudit {
            source_name,
            entries,
        })
    }

    async fn create_source(
        &self,
        hash: &str,
        id: uuid::Uuid,
        input: NewSource,
    ) -> Result<bool, Error> {
        let mut tx = begin(&self.pool).await?;
        let actor = context(&mut tx, hash).await?;
        if !self.permit(&mut tx, hash, Crud::Create).await? {
            return Err(Error::Denied);
        }
        let can_read = self.permit(&mut tx, hash, Crud::Read).await?;
        let id = id.to_string();
        sqlx::query(
            "INSERT INTO service_source (source_id,owner_id,display_name,source_code) VALUES ($1::text::uuid,$2,$3,$4)",
        )
        .bind(&id)
        .bind(&actor)
        .bind(input.name)
        .bind(input.code)
        .execute(&mut *tx)
        .await
        .map_err(|error| match error.as_database_error() {
            Some(db) if db.is_unique_violation() && db.constraint() == Some("service_source_owner_code_key") => Error::Duplicate,
            _ => Error::Unavailable,
        })?;
        crate::common::audit::record(&mut *tx, &actor, &id, "register_source", "registered")
            .await
            .map_err(|_| Error::Unavailable)?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(can_read)
    }
}
