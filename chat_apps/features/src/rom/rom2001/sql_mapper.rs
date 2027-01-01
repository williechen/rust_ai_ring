//! ROM2001 建房儲存邊界的結果型別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// 建房儲存邊界回傳的授權、分類與資料庫錯誤。
pub enum CreateRoomFailure {
    Unauthorized,
    Forbidden,
    UnknownCategory,
    Conflict,
    Unavailable,
}
