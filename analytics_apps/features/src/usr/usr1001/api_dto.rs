/// 帳號管理頁可顯示的檢視者資料；不攜帶資料庫 row 型別。
pub(crate) struct ViewerDetail {
    pub(crate) id: String,
    pub(crate) account: String,
    pub(crate) status: String,
    pub(crate) joined: String,
}

/// 帳號管理稽核的顯示投影。
pub(crate) struct ViewerAuditRow {
    pub(crate) utc: String,
    pub(crate) actor: String,
    pub(crate) action: String,
    pub(crate) result: String,
}

#[derive(Debug)]
pub(crate) enum InspectionError {
    Forbidden,
    NotFound,
    Unavailable,
}
