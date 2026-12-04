use std::future::Future;

/// 生活窗開關所需的資料讀取介面。啟動預設由獨立用例管理。
pub(crate) trait LifeWindowStore {
    type Profile;

    fn load_profile(&self, id: &str) -> impl Future<Output = Result<Self::Profile, String>> + Send;
    fn check_activity(&self, id: &str) -> impl Future<Output = Result<(), String>> + Send;
}

/// 讀取特定寵物當前的散步資格。
pub(crate) trait RoamEligibilityStore {
    fn walk_enabled(&self, id: &str) -> impl Future<Output = Result<bool, String>> + Send;
}

pub(crate) trait IdleChoiceStore {
    fn write_choice(
        &self,
        id: &str,
        choice: &str,
    ) -> impl Future<Output = Result<(), String>> + Send;
    fn read_choice(
        &self,
        id: &str,
        outside: bool,
    ) -> impl Future<
        Output = Result<crate::pml::pml2001::api_dto::implementation::ActivityStatus, String>,
    > + Send;
}
