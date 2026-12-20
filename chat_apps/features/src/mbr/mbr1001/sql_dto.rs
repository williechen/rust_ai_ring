/// 管理端可以顯示的會員欄位，不包含密碼、Email、生日或識別憑證。
#[derive(sqlx::FromRow)]
pub(crate) struct MemberRow {
    pub(crate) id: String,
    pub(crate) account: String,
    pub(crate) display_name: String,
    pub(crate) status: String,
}

/// 管理端可見的單一會員資料。
#[derive(sqlx::FromRow)]
pub(crate) struct MemberDetail {
    pub(crate) account: String,
    pub(crate) status: String,
    pub(crate) joined: String,
    pub(crate) id: String,
}
