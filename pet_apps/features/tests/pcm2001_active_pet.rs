use pet_features::config::stores::pet_store;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::sqlite::SqlitePoolOptions;

async fn selected(pool: &sqlx::SqlitePool) -> Option<String> {
    sqlx::query_scalar("SELECT pet_id FROM local_pet_selection WHERE slot=1")
        .fetch_optional(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn explicit_selection_survives_reopen_and_rejects_unknown_id() {
    let path = std::env::temp_dir().join(format!("day24-pet-{}.sqlite", uuid::Uuid::new_v4()));

    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options.clone())
        .await
        .unwrap();

    sqlx::migrate!("./migrations").run(&pool).await.unwrap();

    let store = pet_store(pool.clone());

    assert!(selected(&pool).await.is_none());

    store.create("小橘").await.unwrap();
    store.create("小綠").await.unwrap();
    assert!(selected(&pool).await.is_none());

    let chosen = store.list().await.unwrap().remove(1);
    assert_eq!(store.select(&chosen.id).await.unwrap(), chosen);

    assert!(store.select("missing-id").await.is_err());
    assert_eq!(selected(&pool).await.as_ref(), Some(&chosen.id));

    pool.close().await;
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    assert_eq!(selected(&pool).await, Some(chosen.id));
    pool.close().await;
    std::fs::remove_file(path).unwrap();
}
