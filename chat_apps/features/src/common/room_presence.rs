//! 房間在線人數的跨功能介面；由持有連線的 MSG2001 實作。

/// 只暴露每個房間去重後的人數，不洩漏會員身分或 Session。
pub trait OnlineRoomCounts: Send + Sync {
    fn snapshot(&self) -> std::collections::HashMap<String, usize>;
}
