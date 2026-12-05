use crate::rpt::rpt1001::api_service::implementation::SummaryRow;
use crate::rpt::rpt1001::api_service::implementation::SummaryStore;
pub struct PgSummary(pub sqlx::PgPool);
impl SummaryStore for PgSummary {
    type Error = sqlx::Error;

    async fn read(&self, source: &str, kind: &str) -> Result<Vec<SummaryRow>, Self::Error> {
        let rows = if kind.is_empty() {
            crate::evi::evi1001::sql_service::storage::summary_for_source(&self.0, source).await?
        } else {
            crate::evi::evi1001::sql_service::storage::summary_for_source_and_type(
                &self.0, source, kind,
            )
            .await?
        };
        Ok(rows
            .into_iter()
            .map(|r| SummaryRow {
                source_app: r.source_app,
                event_type: r.event_type,
                total: r.total,
            })
            .collect())
    }
}

/// 日期與文字條件由同一查詢傳入；空白日期不加入限制。
pub struct PgFilteredSummary {
    pub pool: sqlx::PgPool,
    pub start: Option<String>,
    pub end: Option<String>,
}
impl SummaryStore for PgFilteredSummary {
    type Error = crate::rpt::rpt1001::sql_service::daily::DailyError;
    async fn read(&self, source: &str, kind: &str) -> Result<Vec<SummaryRow>, Self::Error> {
        let start = self
            .start
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty());
        let end = self.end.as_deref().map(str::trim).filter(|v| !v.is_empty());
        if start.is_some_and(|v| !crate::rpt::rpt1001::api_service::daily::date_shape(v))
            || end.is_some_and(|v| !crate::rpt::rpt1001::api_service::daily::date_shape(v))
        {
            return Err(crate::rpt::rpt1001::sql_service::daily::DailyError::Invalid);
        }
        let valid: bool = sqlx::query_scalar("SELECT COALESCE($1::date <= $2::date,true)")
            .bind(start)
            .bind(end)
            .fetch_one(&self.pool)
            .await?;
        if !valid {
            return Err(crate::rpt::rpt1001::sql_service::daily::DailyError::Invalid);
        }
        let rows = sqlx::query_as::<_, crate::evi::evi1001::sql_service::storage::EventSummary>(
            r#"SELECT p.source_app
                ,c.wire_value AS event_type
                ,COUNT(*)::bigint AS total
            FROM product_events p 
            JOIN codemap c 
                ON c.category='event_type' 
                AND c.code=p.event_type
            WHERE p.source_app=$1 
                AND ($2='' 
                    OR c.wire_value ILIKE $2 ESCAPE '\' 
                    OR c.value ILIKE $2 ESCAPE '\')
                AND ($3::date IS NULL 
                    OR p.occurred_at>=($3::date::timestamp AT TIME ZONE 'UTC'))
                AND ($4::date IS NULL 
                    OR p.occurred_at<($4::date::timestamp AT TIME ZONE 'UTC'))
            GROUP BY p.source_app,c.wire_value 
            ORDER BY c.wire_value COLLATE "default""#,
        )
        .bind(source)
        .bind(crate::rpt::rpt1001::sql_service::search::pattern(kind))
        .bind(start)
        .bind(end)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| SummaryRow {
                source_app: r.source_app,
                event_type: r.event_type,
                total: r.total,
            })
            .collect())
    }
}

impl crate::rpt::rpt1001::api_service::export::ExportStore for super::daily::PgDailyReport {
    async fn summary_rows(
        &self,
        source: &str,
        event_type: &str,
        start: Option<String>,
        end: Option<String>,
    ) -> Result<Vec<SummaryRow>, Self::Error> {
        let store = PgFilteredSummary {
            pool: self.0.clone(),
            start,
            end,
        };
        store.read(source, event_type).await
    }
}
