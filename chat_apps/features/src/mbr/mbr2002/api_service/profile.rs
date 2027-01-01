//! 本人資料讀寫規則；身分與授權由儲存邊界在交易內重驗。

use crate::mbr::mbr2002::api_dto::{MemberProfile, ProfileUpdate};
use crate::mbr::mbr2002::sql_mapper::ProfileStore;

pub const ACTION: &str = "member-profile-update";

/// 區分身分、授權、輸入及持久化失敗，供既有 HTTP 入口映射。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileError {
    Unauthorized,
    Forbidden,
    InvalidInput,
    Conflict,
    Unavailable,
}

/// 讀取已驗證工作階段的本人資料。
pub async fn read(store: &dyn ProfileStore, digest: &str) -> Result<MemberProfile, ProfileError> {
    store.read_authorized(digest, ACTION).await
}

/// 驗證輸入，再於同一交易重驗身分與 Action 並儲存本人資料。
pub async fn update(
    store: &dyn ProfileStore,
    digest: &str,
    input: ProfileUpdate,
) -> Result<MemberProfile, ProfileError> {
    let name = input.display_name.trim();
    let email = input.email.trim().to_ascii_lowercase();
    let parts: Vec<_> = email.split('@').collect();
    if !(1..=32).contains(&name.chars().count())
        || name.chars().any(char::is_control)
        || !email.is_ascii()
        || email.len() > 254
        || email
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        || parts.len() != 2
        || parts[0].is_empty()
        || !parts[1].contains('.')
        || parts[1].starts_with('.')
        || parts[1].ends_with('.')
    {
        return Err(ProfileError::InvalidInput);
    }
    store.update_checked(digest, ACTION, name, &email).await
}
