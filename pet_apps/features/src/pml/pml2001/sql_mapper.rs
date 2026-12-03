use std::future::Future;

/// 生活窗開關所需的資料讀取介面。啟動預設由獨立用例管理。
pub(crate) trait LifeWindowStore {
    type Profile;

    fn load_profile(&self, id: &str) -> impl Future<Output = Result<Self::Profile, String>> + Send;
    fn check_activity(&self, id: &str) -> impl Future<Output = Result<(), String>> + Send;
}
