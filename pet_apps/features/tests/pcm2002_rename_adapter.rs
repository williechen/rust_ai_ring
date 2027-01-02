use pet_features::config::stores::pet_store;
use pet_features::pcm::pcm2002::api_service::implementation::{
    self as settings, PetSettings, SettingsProfile,
};
use pet_features::pcm::pcm2002::sql_service::settings::SqlitePetSettings;

struct Quiet;
impl settings::ProfileNotification for Quiet {
    fn notify(&self, _: &str, _: &SettingsProfile) -> Result<(), String> {
        Ok(())
    }
}

/// 與設定頁相同：以載入時的快照比對後，只改名稱。
async fn rename(pool: &sqlx::SqlitePool, id: &str, name: &str) -> Result<String, String> {
    let store = SqlitePetSettings(pool.clone());
    let original = store.load("a").await?;
    let changed = SettingsProfile {
        name: name.into(),
        ..original.clone()
    };
    settings::save_checked_and_notify(&store, &Quiet, id, changed, original)
        .await
        .map(|saved| saved.profile.name)
}

#[sqlx::test(migrations = "./migrations")]
async fn pcm2002_integration_003_rename_preserves_owner_activity_and_other_profiles(
    pool: sqlx::SqlitePool,
) {
    sqlx::query(
        "INSERT INTO pet_owner(id,name) VALUES('local-owner','主人'),('foreign','其他主人')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO pet_profile(id,name,species,owner_id,is_default_closure) VALUES('a','第一隻','tortoise','local-owner',1),('b','第二隻','tortoise','foreign',1)").execute(&pool).await.unwrap();
    let store = pet_store(pool.clone());
    assert_eq!(rename(&pool, "a", "  新名稱  ").await.unwrap(), "新名稱");
    assert!(rename(&pool, "b", "越權").await.is_err());
    assert!(rename(&pool, "a", " ").await.is_err());
    assert_eq!(store.profile("a").await.unwrap().name, "新名稱");
    assert!(store.profile("b").await.is_err());
    let rows: Vec<(String, String, String, i64)> =
        sqlx::query_as("SELECT id,name,owner_id,is_default_closure FROM pet_profile ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            ("a".into(), "新名稱".into(), "local-owner".into(), 1),
            ("b".into(), "第二隻".into(), "foreign".into(), 1)
        ]
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM pet_activity")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}
