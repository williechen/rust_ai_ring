//! 本人資料用例的輸入與已保存資料。

/// 本人資料更新命令；呼叫者不得指定其他會員 ID。
pub struct ProfileUpdate {
    pub display_name: String,
    pub email: String,
}

/// 從持久層讀回的本人資料。
pub struct MemberProfile {
    pub display_name: String,
    pub email: String,
}
