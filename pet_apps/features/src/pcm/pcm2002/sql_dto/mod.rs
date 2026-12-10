#[derive(sqlx::FromRow)]
pub struct StoredIdleAsset {
    pub asset_id: String,
    pub sha256: String,
    pub size_bytes: i64,
}
