//! MBR2002 本人資料持久化介面。

use async_trait::async_trait;

use crate::mbr::mbr2002::api_dto::MemberProfile;
use crate::mbr::mbr2002::api_service::profile::ProfileError;

/// 本人資料 DAO；更新必須重驗授權並在提交前讀回保存值。
#[async_trait]
pub trait ProfileStore: Send + Sync {
    /// 核對本人 Session、Action 與首次改密後讀取資料。
    async fn read_authorized(
        &self,
        digest: &str,
        action: &str,
    ) -> Result<MemberProfile, ProfileError>;

    /// 在寫入交易內重驗身分與授權，更新並讀回資料。
    async fn update_checked(
        &self,
        digest: &str,
        action: &str,
        name: &str,
        email: &str,
    ) -> Result<MemberProfile, ProfileError>;
}
