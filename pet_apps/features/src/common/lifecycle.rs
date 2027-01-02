//! 寵物生命週期操作的全產品序列化。

// 產品目前單程序；全域序列化所有出／入籠、選取與啟動恢復。
// 不持有 std::sync::MutexGuard 跨 await；Tauri command future 仍可 Send。
static LIFECYCLE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// 取得生命週期鎖；持有期間其他生命週期操作會等候。
pub(crate) async fn lifecycle_guard() -> tokio::sync::MutexGuard<'static, ()> {
    LIFECYCLE.lock().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lifecycle_lock_excludes_a_second_operation() {
        let first = lifecycle_guard().await;
        assert!(LIFECYCLE.try_lock().is_err());
        drop(first);
        let _second = tokio::time::timeout(std::time::Duration::from_secs(5), lifecycle_guard())
            .await
            .expect("釋放第一個操作後，下一個操作應可取得生命週期鎖");
    }
}
