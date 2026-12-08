#[derive(sqlx::FromRow)]
pub(super) struct SourceRow {
    pub id: String,
    pub display_name: String,
    pub source_code: String,
    pub registrant: String,
}
