use crate::rpt::rpt1001::sql_dto::SummaryRow;
use crate::rpt::rpt1001::sql_mapper::{EventDictionary, SummaryStore};
use crate::rpt::rpt1001::sql_service::search::date_shape;

pub struct PgSummary(pub sqlx::PgPool);
impl SummaryStore for PgSummary {
    type Error = sqlx::Error;

    async fn read(&self, source: &str, kind: &str) -> Result<Vec<SummaryRow>, Self::Error> {
        super::event_summary::summary_for_source_and_type(&self.0, source, kind).await
    }
}

impl EventDictionary for PgSummary {
    type Error = sqlx::Error;

    async fn names(
        &self,
        sources: &[String],
        events: &[String],
    ) -> Result<Vec<(String, String, String)>, Self::Error> {
        sqlx::query_as(
            "SELECT category
                , COALESCE(wire_value, code)
                , value
            FROM codemap
            WHERE (category = 'source_app'
                AND code = ANY($1))
                OR (category = 'event_type'
                    AND wire_value = ANY($2)
                )",
        )
        .bind(sources)
        .bind(events)
        .fetch_all(&self.0)
        .await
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
        if start.is_some_and(|v| !date_shape(v)) || end.is_some_and(|v| !date_shape(v)) {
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
        sqlx::query_as::<_, SummaryRow>(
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
        .await
        .map_err(Into::into)
    }
}

impl super::daily::PgDailyReport {
    /// 以同一資料庫連線組裝指定日期範圍的摘要讀取介面。
    pub(crate) fn summary_for_range(
        &self,
        start: Option<String>,
        end: Option<String>,
    ) -> PgFilteredSummary {
        PgFilteredSummary {
            pool: self.0.clone(),
            start,
            end,
        }
    }
}
