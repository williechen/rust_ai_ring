//! RPT1001 已提交事件的彙總與顯示名稱查詢。
use crate::rpt::rpt1001::sql_dto::SummaryRow;

pub async fn summary_for_source(
    pool: &sqlx::PgPool,
    source: &str,
) -> Result<Vec<SummaryRow>, sqlx::Error> {
    sqlx::query_as::<_, SummaryRow>(
        r#"SELECT p.source_app
            , c.wire_value AS event_type
            , COUNT(*)::bigint AS total
        FROM product_events AS p
        JOIN codemap AS c 
            ON c.category = 'event_type' 
            AND c.code = p.event_type
        WHERE p.source_app = $1
        GROUP BY p.source_app
            , c.wire_value
        ORDER BY c.wire_value COLLATE "default""#,
    )
    .bind(source)
    .fetch_all(pool)
    .await
}

/// 按單一來源與事件類型文字聚合；文字採不分大小寫的包含比對。
pub async fn summary_for_source_and_type(
    pool: &sqlx::PgPool,
    source: &str,
    event_type: &str,
) -> Result<Vec<SummaryRow>, sqlx::Error> {
    if event_type.trim().is_empty() {
        return summary_for_source(pool, source).await;
    }
    sqlx::query_as::<_, SummaryRow>(
        r#"SELECT p.source_app
            , c.wire_value AS event_type
            , COUNT(*)::bigint AS total
        FROM product_events AS p
        JOIN codemap AS c 
            ON c.category = 'event_type' 
            AND c.code = p.event_type
        WHERE p.source_app = $1 
            AND (c.wire_value ILIKE $2 ESCAPE '\' OR c.value ILIKE $2 ESCAPE '\')
        GROUP BY p.source_app
            , c.wire_value
        ORDER BY c.wire_value COLLATE "default""#,
    )
    .bind(source)
    .bind(super::search::pattern(event_type))
    .fetch_all(pool)
    .await
}

pub async fn dashboard_dictionary(
    pool: &sqlx::PgPool,
    visible_sources: &[String],
    visible_events: &[String],
) -> Result<Vec<(String, String, String)>, sqlx::Error> {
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
    .bind(visible_sources)
    .bind(visible_events)
    .fetch_all(pool)
    .await
}

#[cfg(all(test, feature = "postgres-integration"))]
mod exact_kind_adapter_tests {
    use crate::rpt::rpt1001::sql_dto::SummaryRow;
    use crate::rpt::rpt1001::sql_service::event_summary::summary_for_source_and_type;

    #[sqlx::test(migrations = "./migrations")]
    async fn exact_kind_counts_committed_rows_only_for_requested_source(pool: sqlx::PgPool) {
        for (source, kind) in [
            ("web_chat", "chat.message.persisted"),
            ("web_chat", "chat.message.persisted"),
            ("web_chat", "chat.room.created"),
            ("desktop_pet", "chat.message.persisted"),
        ] {
            sqlx::query(
                "INSERT INTO product_events (source_app,event_id,schema_version,event_type)
                 VALUES ($1,$2,1,$3)",
            )
            .bind(source)
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(kind)
            .execute(&pool)
            .await
            .unwrap();
        }
        let chat = summary_for_source_and_type(&pool, "web_chat", "chat.message.persisted")
            .await
            .unwrap();
        assert_eq!(
            chat,
            vec![SummaryRow {
                source_app: "web_chat".into(),
                event_type: "chat.message.persisted".into(),
                total: 2,
            }]
        );
        let pet = summary_for_source_and_type(&pool, "desktop_pet", "chat.message.persisted")
            .await
            .unwrap();
        assert_eq!(pet[0].total, 1);
        assert_eq!(pet.len(), 1);
        assert!(
            summary_for_source_and_type(&pool, "web_chat", "' OR TRUE --")
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            summary_for_source_and_type(&pool, "web_chat", "not.recorded")
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn rolled_back_event_is_not_counted(pool: sqlx::PgPool) {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO product_events (source_app,event_id,schema_version,event_type)
             VALUES ('web_chat',$1,1,'chat.message.persisted')",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.rollback().await.unwrap();
        assert!(
            summary_for_source_and_type(&pool, "web_chat", "chat.message.persisted")
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn all_kinds_are_sorted_and_scoped_to_one_source(pool: sqlx::PgPool) {
        for (source, kind) in [
            ("web_chat", "z.last"),
            ("web_chat", "a.first"),
            ("web_chat", "a.first"),
            ("desktop_pet", "pet.only"),
        ] {
            sqlx::query("INSERT INTO product_events(source_app,event_id,schema_version,event_type) VALUES($1,$2,1,$3)")
                .bind(source).bind(uuid::Uuid::new_v4().to_string()).bind(kind)
                .execute(&pool).await.unwrap();
        }
        let rows =
            crate::rpt::rpt1001::sql_service::event_summary::summary_for_source(&pool, "web_chat")
                .await
                .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (&rows[0].event_type, rows[0].total),
            (&"a.first".to_owned(), 2)
        );
        assert_eq!(
            (&rows[1].event_type, rows[1].total),
            (&"z.last".to_owned(), 1)
        );
        assert!(rows.iter().all(|r| r.source_app == "web_chat"));
        for source in ["not.recorded", "' OR TRUE --"] {
            assert!(
                crate::rpt::rpt1001::sql_service::event_summary::summary_for_source(&pool, source)
                    .await
                    .unwrap()
                    .is_empty()
            );
        }
    }
}

#[cfg(all(test, feature = "postgres-integration"))]
mod source_summary_tests {
    use crate::evi::evi1001::api_dto::EventInput;
    use crate::evi::evi1001::sql_mapper::PersistOutcome;
    use crate::rpt::rpt1001::sql_service::event_summary::summary_for_source;
    use sqlx::PgPool;
    use uuid::Uuid;

    #[sqlx::test(migrations = "./migrations")]
    async fn summary_counts_committed_rows_per_source_and_kind(pool: PgPool) {
        let id = Uuid::new_v4();
        for (source, event_id, kind) in [
            ("web_chat", id, "chat.message.persisted"),
            ("web_chat", Uuid::new_v4(), "chat.message.persisted"),
            ("web_chat", Uuid::new_v4(), "chat.room.created"),
            ("desktop_pet", id, "pet.cleanup.succeeded"),
        ] {
            let event = EventInput {
                occurred_at: None,
                schema_version: 1,
                event_id,
                source_app: source.into(),
                event_type: kind.into(),
            };
            assert_eq!(
                crate::evi::evi1001::sql_service::events::persist_event(&pool, &event)
                    .await
                    .unwrap(),
                PersistOutcome::Stored
            );
            assert_eq!(
                crate::evi::evi1001::sql_service::events::persist_event(&pool, &event)
                    .await
                    .unwrap(),
                PersistOutcome::AlreadyExists
            );
        }
        let chat = summary_for_source(&pool, "web_chat").await.unwrap();
        assert_eq!(chat.len(), 2);
        assert_eq!(chat[0].event_type, "chat.message.persisted");
        assert_eq!(chat[0].total, 2);
        assert_eq!(chat[1].event_type, "chat.room.created");
        assert_eq!(chat[1].total, 1);
        assert!(chat.iter().all(|v| v.source_app == "web_chat"));
        let pet = summary_for_source(&pool, "desktop_pet").await.unwrap();
        assert_eq!(pet.len(), 1);
        assert_eq!(pet[0].source_app, "desktop_pet");
        assert_eq!(pet[0].total, 1);

        // 查詢不依賴 event_id 的資料庫型別，既有遷移內容保持不變。
        sqlx::query(
            "ALTER TABLE product_events ALTER COLUMN event_id TYPE UUID USING event_id::uuid",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(summary_for_source(&pool, "web_chat").await.unwrap(), chat);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn empty_and_rolled_back_events_are_not_counted(pool: PgPool) {
        assert!(
            summary_for_source(&pool, "web_chat")
                .await
                .unwrap()
                .is_empty()
        );
        let mut tx = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO product_events(source_app,event_id,schema_version,event_type)
             VALUES ('web_chat',$1,1,'chat.message.persisted')",
        )
        .bind(Uuid::new_v4().to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.rollback().await.unwrap();
        assert!(
            summary_for_source(&pool, "web_chat")
                .await
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(all(test, feature = "postgres-integration"))]
mod source_kind_summary_tests {
    use crate::evi::evi1001::api_dto::EventInput;
    use crate::evi::evi1001::sql_mapper::PersistOutcome;
    use crate::rpt::rpt1001::sql_service::event_summary::summary_for_source;
    use sqlx::PgPool;
    use uuid::Uuid;

    #[sqlx::test(migrations = "./migrations")]
    async fn filters_committed_deduplicated_rows_by_source_and_kind(pool: PgPool) {
        let shared_id = Uuid::new_v4();
        for (source, id, kind) in [
            ("web_chat", shared_id, "chat.message.persisted"),
            ("web_chat", Uuid::new_v4(), "chat.message.persisted"),
            ("web_chat", Uuid::new_v4(), "chat.room.created"),
            ("desktop_pet", shared_id, "chat.message.persisted"),
        ] {
            let event = EventInput {
                occurred_at: None,
                schema_version: 1,
                event_id: id,
                source_app: source.into(),
                event_type: kind.into(),
            };
            assert_eq!(
                crate::evi::evi1001::sql_service::events::persist_event(&pool, &event)
                    .await
                    .unwrap(),
                PersistOutcome::Stored
            );
            assert_eq!(
                crate::evi::evi1001::sql_service::events::persist_event(&pool, &event)
                    .await
                    .unwrap(),
                PersistOutcome::AlreadyExists
            );
        }
        let rows = crate::rpt::rpt1001::sql_service::event_summary::summary_for_source_and_type(
            &pool,
            "web_chat",
            "chat.message.persisted",
        )
        .await
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].source_app, "web_chat");
        assert_eq!(rows[0].event_type, "chat.message.persisted");
        assert_eq!(rows[0].total, 2);
        // SQL 字元視為資料，不變成跨來源的查詢條件。
        assert!(
            crate::rpt::rpt1001::sql_service::event_summary::summary_for_source_and_type(
                &pool,
                "web_chat",
                "' OR TRUE --"
            )
            .await
            .unwrap()
            .is_empty()
        );
        assert!(
            crate::rpt::rpt1001::sql_service::event_summary::summary_for_source_and_type(
                &pool,
                "web_chat",
                "not.recorded"
            )
            .await
            .unwrap()
            .is_empty()
        );
        // 未指定篩選條件時仍可查詢全部事件。
        assert_eq!(
            summary_for_source(&pool, "web_chat").await.unwrap().len(),
            2
        );

        let mut tx = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO product_events(source_app,event_id,schema_version,event_type)
             VALUES ('web_chat',$1,1,'chat.message.persisted')",
        )
        .bind(Uuid::new_v4().to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.rollback().await.unwrap();
        assert_eq!(
            crate::rpt::rpt1001::sql_service::event_summary::summary_for_source_and_type(
                &pool,
                "web_chat",
                "chat.message.persisted"
            )
            .await
            .unwrap()[0]
                .total,
            2
        );

        sqlx::query(
            "ALTER TABLE product_events ALTER COLUMN event_id TYPE UUID USING event_id::uuid",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(
            crate::rpt::rpt1001::sql_service::event_summary::summary_for_source_and_type(
                &pool,
                "web_chat",
                "chat.message.persisted"
            )
            .await
            .unwrap(),
            rows
        );
    }
}

#[cfg(test)]
mod total_tests {

    use crate::rpt::rpt1001::sql_dto::SummaryRow;

    #[test]
    fn total_uses_actual_committed_summary_counts() {
        let rows = [
            SummaryRow {
                source_app: "web_chat".to_owned(),
                event_type: "chat.message.persisted".to_owned(),
                total: 2,
            },
            SummaryRow {
                source_app: "web_chat".to_owned(),
                event_type: "chat.room.created".to_owned(),
                total: 3,
            },
        ];
        assert_eq!(
            crate::rpt::rpt1001::api_service::implementation::checked_count_total(
                rows.iter().map(|row| row.total)
            ),
            Some(5)
        );
    }
}
