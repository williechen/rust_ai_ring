use super::super::api_dto::appearance::{ChangeIdle, IdleSettings};
use super::super::api_service::appearance::{CanonicalPng, hash};
use super::super::sql_dto::StoredIdleAsset;
use super::super::sql_mapper::IdleAppearanceStore;
use super::settings::{read_profile, write_profile};
use sqlx::{Sqlite, SqlitePool, Transaction};

pub struct SqliteIdleAppearance(pub SqlitePool);

async fn snapshot(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<IdleSettings, String> {
    let profile = read_profile(tx, id).await?;
    let (revision, custom_idle): (i64,bool) = sqlx::query_as("SELECT p.profile_revision, EXISTS(SELECT 1 FROM pet_appearance_override a WHERE a.owner_id=p.owner_id AND a.pet_id=p.id AND pose_code='idle') FROM pet_profile p WHERE p.owner_id='local-owner' AND p.id=?")
        .bind(id).fetch_one(&mut **tx).await.map_err(|_|"無法讀取外觀設定")?;
    Ok(IdleSettings {
        profile,
        revision: u32::try_from(revision).map_err(|_| "設定版本無效")?,
        custom_idle,
        available: cfg!(target_os = "linux"),
    })
}
impl IdleAppearanceStore for SqliteIdleAppearance {
    async fn settings(&self, pet: &str) -> Result<IdleSettings, String> {
        let mut tx = self.0.begin().await.map_err(|_| "無法讀取設定")?;
        snapshot(&mut tx, pet).await
    }
    async fn current(&self, pet: &str) -> Result<Option<StoredIdleAsset>, String> {
        let mut tx = self.0.begin().await.map_err(|_| "無法讀取外觀")?;
        read_profile(&mut tx, pet).await?;
        sqlx::query_as("SELECT a.asset_id,a.sha256,a.size_bytes FROM pet_appearance_override o JOIN pet_appearance_asset a USING(owner_id,pet_id,pose_code,asset_id) WHERE o.owner_id='local-owner' AND o.pet_id=? AND o.pose_code='idle'")
            .bind(pet).fetch_optional(&mut *tx).await.map_err(|_|"無法讀取外觀".into())
    }
    async fn commit(
        &self,
        change: &ChangeIdle,
        digest: &str,
        image: &CanonicalPng,
        place: impl FnOnce() -> Result<(), String>,
    ) -> Result<IdleSettings, String> {
        let mut tx = self
            .0
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(|_| "無法開始外觀儲存")?;
        let current = snapshot(&mut tx, &change.id).await?;
        if let Some((pet, fingerprint))=sqlx::query_as::<_,(String,String)>("SELECT pet_id,request_hash FROM pet_appearance_operation WHERE operation_id=? AND owner_id='local-owner'")
            .bind(&change.operation_id).fetch_optional(&mut *tx).await.map_err(|_|"無法查核外觀操作")? {
            if pet!=change.id || fingerprint!=digest { return Err("操作識別已使用".into()); }
            return Ok(current);
        }
        if current.revision != change.revision
            || current.profile != change.expected
            || current.revision == u32::MAX
        {
            return Err("設定已被其他操作更新；草稿保留，請先重新讀取再修改".into());
        }
        let (overall, this_pet):(i64,i64)=sqlx::query_as("SELECT coalesce(sum(size_bytes),0),coalesce(sum(CASE WHEN pet_id=? THEN size_bytes ELSE 0 END),0) FROM pet_appearance_asset")
            .bind(&change.id).fetch_one(&mut *tx).await.map_err(|_|"無法查核外觀容量")?;
        let added = image.bytes.len() as i64;
        if overall + added > 512 * 1024 * 1024 || this_pet + added > 64 * 1024 * 1024 {
            return Err("待機外觀儲存空間不足；未變更既有外觀".into());
        }
        write_profile(&mut tx, &change.id, &change.profile).await?;
        sqlx::query("INSERT INTO pet_appearance_asset(owner_id,pet_id,pose_code,asset_id,sha256,size_bytes,width,height) VALUES('local-owner',?,'idle',?,?,?,?,?)")
            .bind(&change.id).bind(&change.operation_id).bind(hash(&image.bytes)).bind(added).bind(i64::from(image.width)).bind(i64::from(image.height))
            .execute(&mut *tx).await.map_err(|_|"無法寫入外觀資產")?;
        sqlx::query("INSERT INTO pet_appearance_override(owner_id,pet_id,pose_code,asset_id) VALUES('local-owner',?,'idle',?) ON CONFLICT(owner_id,pet_id,pose_code) DO UPDATE SET asset_id=excluded.asset_id")
            .bind(&change.id).bind(&change.operation_id).execute(&mut *tx).await.map_err(|_|"無法更新待機外觀")?;
        sqlx::query("INSERT INTO pet_appearance_operation(operation_id,owner_id,pet_id,request_hash,committed_revision) VALUES(?,'local-owner',?,?,?)")
            .bind(&change.operation_id).bind(&change.id).bind(digest).bind(i64::from(current.revision)+1)
            .execute(&mut *tx).await.map_err(|_|"無法記錄外觀操作")?;
        let result = snapshot(&mut tx, &change.id).await?;
        // 先讓約束及稽核通過，再完成檔案；讀者看不到未提交的引用。
        place()?;
        tx.commit()
            .await
            .map_err(|_| "提交回覆失敗；可用同一操作重試確認")?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[sqlx::test(migrations = "./migrations")]
    async fn pcm2002_integration_001_conflicts_rollback_and_replay(pool: SqlitePool) {
        sqlx::query(
            "INSERT INTO pet_owner(id,name) VALUES('local-owner','本機'),('foreign','他人')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO pet_profile(id,name,owner_id,species) VALUES('a','甲','local-owner','tortoise'),('b','乙','foreign','tortoise')").execute(&pool).await.unwrap();
        let store = SqliteIdleAppearance(pool.clone());
        let snapshot = store.settings("a").await.unwrap();
        assert!(store.settings("b").await.is_err());
        let image = CanonicalPng {
            bytes: vec![42],
            width: 100,
            height: 100,
        };
        let mut change = ChangeIdle {
            id: "a".into(),
            expected: snapshot.profile.clone(),
            profile: snapshot.profile,
            revision: 0,
            operation_id: "op".into(),
            candidate: String::new(),
        };
        change.profile.name = "甲新名".into();
        assert!(
            store
                .commit(
                    &change,
                    &hash(b"request"),
                    &image,
                    || Err("寫檔失敗".into())
                )
                .await
                .is_err()
        );
        assert_eq!(store.settings("a").await.unwrap().revision, 0);
        sqlx::query("CREATE TRIGGER reject_asset BEFORE INSERT ON pet_appearance_asset BEGIN SELECT RAISE(ABORT,'injected'); END").execute(&pool).await.unwrap();
        assert!(
            store
                .commit(&change, &hash(b"request"), &image, || panic!(
                    "約束失敗不得落檔"
                ))
                .await
                .is_err()
        );
        assert_eq!(store.settings("a").await.unwrap().profile.name, "甲");
        assert!(store.current("a").await.unwrap().is_none());
        sqlx::query("DROP TRIGGER reject_asset")
            .execute(&pool)
            .await
            .unwrap();
        let saved = store
            .commit(&change, &hash(b"request"), &image, || Ok(()))
            .await
            .unwrap();
        assert_eq!(saved.profile.name, "甲新名");
        assert_eq!(saved.revision, 1);
        let replay = store
            .commit(&change, &hash(b"request"), &image, || {
                panic!("已提交操作不得再寫檔")
            })
            .await
            .unwrap();
        assert_eq!(replay.revision, 1);
        change.operation_id = "next".into();
        assert!(
            store
                .commit(&change, &hash(b"request"), &image, || panic!(
                    "過期不得寫檔"
                ))
                .await
                .is_err()
        );
    }
}

#[cfg(test)]
#[tokio::test]
async fn pcm2002_integration_002_preserves_every_existing_migration_and_profile() {
    let all = sqlx::migrate!("./migrations");
    let legacy = sqlx::migrate::Migrator::with_migrations(
        all.iter()
            .filter(|m| m.version <= 20261109073000)
            .cloned()
            .collect(),
    );
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    legacy.run(&pool).await.unwrap();
    sqlx::raw_sql("INSERT INTO pet_owner(id,name) VALUES('local-owner','本機');
        INSERT INTO pet_profile(id,name,owner_id,species,image_path,is_default_closure) VALUES('a','甲','local-owner','tortoise','legacy-reference',1);
        INSERT INTO pet_extra(id,pet_id,owner_id,category,content) VALUES('like','a','local-owner','喜好','陽光');
        INSERT INTO pet_activity(id,pet_id,owner_id,activity_type,is_activity) VALUES('walk','a','local-owner','walk',1);")
        .execute(&pool).await.unwrap();
    let ledger = || {
        sqlx::query_as::<_, (i64, Vec<u8>)>(
            "SELECT version, checksum FROM _sqlx_migrations ORDER BY version",
        )
        .fetch_all(&pool)
    };
    let before = ledger().await.unwrap();
    assert_eq!(before.len(), 8);
    all.run(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    let after = ledger().await.unwrap();
    assert_eq!(&after[..before.len()], &before);
    assert_eq!(after.len(), 9);
    let store = SqliteIdleAppearance(pool.clone());
    let settings = store.settings("a").await.unwrap();
    assert_eq!(settings.profile.name, "甲");
    assert_eq!(settings.profile.likes, vec!["陽光"]);
    assert_eq!(settings.revision, 0);
    assert!(!settings.custom_idle);
    assert!(store.current("a").await.unwrap().is_none());
    assert_eq!(
        sqlx::query_as::<_, (String, bool)>(
            "SELECT image_path,is_default_closure FROM pet_profile WHERE id='a'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        ("legacy-reference".into(), true)
    );
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT is_activity FROM pet_activity WHERE id='walk'")
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    assert!(
        sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&pool)
            .await
            .unwrap()
            .is_empty()
    );
}
