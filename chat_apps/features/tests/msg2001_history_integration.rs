mod storage {
    use chat_features::common::domain::MessageAuthor;
    use chat_features::common::sql_mapper::room_message::MessageRepository;
    use chat_features::msg::msg2001::sql_service::messages::SqliteMessageRepository;

    #[sqlx::test(migrations = "./migrations")]
    async fn saved_history_is_ordered_and_room_scoped(pool: sqlx::SqlitePool) {
        let messages = SqliteMessageRepository::new(pool.clone());
        for id in ["room-a", "room-b"] {
            sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES(?1,?2,?3,'',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)")
                .bind(id).bind("default-category").bind(id).execute(&pool).await.unwrap();
        }
        for (id, room, kind, author) in [
            ("a1", "room-a", "anonymous_user", None),
            ("b1", "room-b", "anonymous_user", None),
            ("a2", "room-a", "user", Some("member")),
            ("a3", "room-a", "ai", Some("persona")),
            ("a4", "room-a", "system", None),
        ] {
            sqlx::query("INSERT INTO messages(id,room_id,author_kind,author_id,content) VALUES(?1,?2,?3,?4,?1)")
                .bind(id).bind(room).bind(kind).bind(author).execute(&pool).await.unwrap();
        }
        let history = messages.list_by_room("room-a").await.unwrap();
        assert_eq!(
            history.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["a1", "a2", "a3", "a4"]
        );
        assert_eq!(
            history.into_iter().map(|m| m.author).collect::<Vec<_>>(),
            vec![
                MessageAuthor::AnonymousUser,
                MessageAuthor::User {
                    user_id: "member".into()
                },
                MessageAuthor::Ai {
                    persona_id: "persona".into()
                },
                MessageAuthor::System,
            ]
        );
        assert!(messages.list_by_room("missing").await.unwrap().is_empty());
    }
}

mod http {
    use axum::Extension;
    use axum::extract::Path;
    use axum::extract::State;
    use axum::http::HeaderMap;
    use axum::http::StatusCode;
    use axum::http::header;
    use chat_features::config::state::AppState;
    use chat_features::msg::msg2001::api_router::room_http::room_history;
    use std::sync::Arc;

    #[tokio::test]
    async fn history_denies_anonymous_and_excluded_member() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        chat_features::common::database::migrate(&db).await.unwrap();
        sqlx::query("INSERT INTO rooms(id,category_room_id,name,desc,created_at,updated_at) VALUES('room-a','default-category','房間','',CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO mbr_user(id,user_acnt,user_pd,user_email,user_name,user_status,is_init_pd,created_at,updated_at) VALUES('u46','u46','hash','u46@example.invalid','User','active',FALSE,CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").execute(&db).await.unwrap();
        let raw = "e".repeat(64);
        sqlx::query("INSERT INTO mbr_session(id,mbr_user_id,token_hash,expires_at) VALUES('s46','u46',?1,unixepoch()+60)").bind(shared::auth::token_digest(&raw)).execute(&db).await.unwrap();
        let repo = Arc::new(
            chat_features::msg::msg2001::sql_service::messages::SqliteMessageRepository::new(
                db.clone(),
            ),
        );
        sqlx::query("INSERT INTO messages(id,room_id,author_kind,content) VALUES('saved','room-a','anonymous_user','已儲存')").execute(&db).await.unwrap();
        let state = AppState::new(
            leptos_config::get_configuration(None)
                .unwrap()
                .leptos_options,
            Arc::new(
                chat_features::rom::rom2001::sql_service::rooms::SqliteRoomRepository::new(
                    db.clone(),
                ),
            ),
            repo,
        );
        assert_eq!(
            room_history(
                State(state.clone()),
                Extension(db.clone()),
                Extension(chat_features::config::composition::member_access(
                    db.clone()
                )),
                Path("room-a".into()),
                HeaderMap::new()
            )
            .await
            .unwrap_err(),
            StatusCode::UNAUTHORIZED
        );
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            format!("chat_session={raw}").parse().unwrap(),
        );
        let result = room_history(
            State(state.clone()),
            Extension(db.clone()),
            Extension(chat_features::config::composition::member_access(
                db.clone(),
            )),
            Path("room-a".into()),
            headers.clone(),
        )
        .await
        .unwrap()
        .0;
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].content, "已儲存");
        sqlx::query("UPDATE mbr_user SET is_init_pd=TRUE WHERE id='u46'")
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(
            room_history(
                State(state.clone()),
                Extension(db.clone()),
                Extension(chat_features::config::composition::member_access(
                    db.clone()
                )),
                Path("room-a".into()),
                headers.clone()
            )
            .await
            .unwrap_err(),
            StatusCode::FORBIDDEN
        );
        sqlx::query("UPDATE mbr_user SET is_init_pd=FALSE WHERE id='u46'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO mbr_exclude(id,mbr_user_id,room_id) VALUES('e46','u46','room-a')")
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(
            room_history(
                State(state),
                Extension(db.clone()),
                Extension(chat_features::config::composition::member_access(
                    db.clone()
                )),
                Path("room-a".into()),
                headers
            )
            .await
            .unwrap_err(),
            StatusCode::FORBIDDEN
        );
        db.close().await;
    }
}
