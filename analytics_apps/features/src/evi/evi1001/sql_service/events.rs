use sqlx::PgPool;

use crate::evi::evi1001::api_dto::EventInput;
use crate::evi::evi1001::api_service::input::valid_event;
pub use crate::evi::evi1001::sql_mapper::PersistOutcome;

#[derive(Debug)]
pub enum PersistError {
    Invalid,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for PersistError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

async fn lookup_existing_event(
    pool: &PgPool,
    source_app: &str,
    event_id: &str,
    occurred_at: Option<&str>,
) -> Result<(i16, String, bool), sqlx::Error> {
    sqlx::query_as(
        r#"SELECT p.schema_version
            , c.wire_value
            , p.occurred_at IS NOT DISTINCT FROM $3::timestamptz
        FROM product_events AS p
        JOIN codemap AS c 
            ON c.category = 'event_type' 
            AND c.code = p.event_type
        WHERE p.source_app = $1 
            AND p.event_id = $2"#,
    )
    .bind(source_app)
    .bind(event_id)
    .bind(occurred_at)
    .fetch_one(pool)
    .await
}

pub async fn persist_event(
    pool: &PgPool,
    event: &EventInput,
) -> Result<PersistOutcome, PersistError> {
    if !valid_event(event) {
        return Err(PersistError::Invalid);
    }
    let event_id = event.event_id.to_string();
    let mut tx = pool.begin().await?;
    let inserted = sqlx::query(
        r#"INSERT INTO product_events (source_app
            , event_id
            , schema_version
            , event_type
            , occurred_at
        ) VALUES ($1, $2, $3, $4, $5::timestamptz)
        ON CONFLICT (source_app, event_id) 
        DO NOTHING"#,
    )
    .bind(&event.source_app)
    .bind(&event_id)
    .bind(i16::try_from(event.schema_version).expect("schema v1"))
    .bind(&event.event_type)
    .bind(event.occurred_at.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .and_then(|e| e.code())
            .is_some_and(|c| matches!(c.as_ref(), "22007" | "22008" | "22009"))
        {
            PersistError::Invalid
        } else {
            PersistError::Database(error)
        }
    })?
    .rows_affected();

    let outcome = if inserted == 1 {
        tx.commit().await?;
        PersistOutcome::Stored
    } else {
        // 未提交的事件不可留下新的字典映射。
        tx.rollback().await?;
        let previous = lookup_existing_event(
            pool,
            &event.source_app,
            &event_id,
            event.occurred_at.as_deref(),
        )
        .await?;
        if previous.0 == event.schema_version as i16 && previous.1 == event.event_type && previous.2
        {
            PersistOutcome::AlreadyExists
        } else {
            PersistOutcome::IdentityConflict
        }
    };

    Ok(outcome)
}

pub(crate) struct PgEventWriter<'a>(pub(crate) &'a sqlx::PgPool);

impl crate::evi::evi1001::sql_mapper::EventWriter for PgEventWriter<'_> {
    async fn write(
        &self,
        event: &crate::evi::evi1001::api_dto::EventInput,
    ) -> Result<PersistOutcome, crate::evi::evi1001::sql_mapper::EventWriteError> {
        use crate::evi::evi1001::sql_mapper::EventWriteError;
        persist_event(self.0, event)
            .await
            .map_err(|error| match error {
                PersistError::Invalid => EventWriteError::Invalid,
                PersistError::Database(_) => EventWriteError::Unavailable,
            })
    }
}
