pub struct SqliteCageQuery(pub sqlx::SqlitePool);
impl crate::pml::pml2001::api_service::implementation::CageQuery for SqliteCageQuery {
    async fn read(&self, id: &str) -> Result<bool, String> {
        crate::pml::pml2001::sql_service::storage::read_caged(&self.0, id).await
    }
}
