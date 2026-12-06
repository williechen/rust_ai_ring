use crate::pml::pml2001::sql_mapper::LifeWindowStore;

/// 讀取指定寵物的資料與活動狀態，再交由原生視窗轉接器開窗。
pub(crate) async fn open_life_window<S: LifeWindowStore>(
    store: &S,
    id: &str,
    open: impl FnOnce(&S::Profile) -> Result<(), String>,
) -> Result<(), String> {
    let _operation = lifecycle_guard().await;
    let pet = store.load_profile(id).await?;
    restore_life_window(store, id, || open(&pet)).await
}

/// 用啟動流程已讀取的資料恢復生活窗，保留每隻寵物的活動檢查。
pub(crate) async fn restore_life_window(
    store: &impl LifeWindowStore,
    id: &str,
    open: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    store.check_activity(id).await?;
    open()
}

/// 資料檢查通過才要求關閉生活窗，並回傳原生關窗結果。
pub(crate) async fn close_life_window(
    store: &impl LifeWindowStore,
    id: &str,
    close: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let _operation = lifecycle_guard().await;
    store.load_profile(id).await?;
    store.check_activity(id).await?;
    close()
}

/// 只在指定寵物仍存在時，交給原生視窗層定位生活窗。
pub(crate) async fn find_life_window(
    store: &impl LifeWindowStore,
    id: &str,
    focus: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let _operation = lifecycle_guard().await;
    store.load_profile(id).await?;
    focus()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Store {
        calls: Mutex<Vec<String>>,
        bad_profile: bool,
        bad_activity: bool,
    }

    impl Store {
        fn record(&self, operation: &str, id: &str) {
            self.calls.lock().unwrap().push(format!("{operation}:{id}"));
        }
    }

    impl LifeWindowStore for Store {
        type Profile = String;

        async fn load_profile(&self, id: &str) -> Result<String, String> {
            self.record("profile", id);
            if self.bad_profile {
                Err("資料不存在".into())
            } else {
                Ok(id.to_owned())
            }
        }

        async fn check_activity(&self, id: &str) -> Result<(), String> {
            self.record("activity", id);
            if self.bad_activity {
                Err("活動讀取失敗".into())
            } else {
                Ok(())
            }
        }
    }

    #[tokio::test]
    async fn native_open_and_close_run_only_after_the_requested_pet_is_ready() {
        let store = Store::default();
        open_life_window(&store, "a", |pet| {
            store.record("open", pet);
            Ok(())
        })
        .await
        .unwrap();
        let error = close_life_window(&store, "b", || {
            store.record("close", "b");
            Err("視窗關閉失敗".into())
        })
        .await
        .unwrap_err();
        assert_eq!(error, "視窗關閉失敗");
        assert_eq!(
            *store.calls.lock().unwrap(),
            [
                "profile:a",
                "activity:a",
                "open:a",
                "profile:b",
                "activity:b",
                "close:b"
            ]
        );
    }

    #[tokio::test]
    async fn rejected_profile_or_activity_has_no_native_side_effect() {
        let store = Store {
            bad_profile: true,
            ..Store::default()
        };
        let result = close_life_window(&store, "a", || panic!("資料讀取失敗時不可關窗")).await;
        assert_eq!(result.unwrap_err(), "資料不存在");
        assert_eq!(*store.calls.lock().unwrap(), ["profile:a"]);

        let store = Store {
            bad_activity: true,
            ..Store::default()
        };
        let result = open_life_window(&store, "a", |_| panic!("活動讀取失敗時不可開窗")).await;
        assert_eq!(result.unwrap_err(), "活動讀取失敗");
        let result = restore_life_window(&store, "b", || panic!("活動讀取失敗時不可恢復")).await;
        assert_eq!(result.unwrap_err(), "活動讀取失敗");
        assert_eq!(
            *store.calls.lock().unwrap(),
            ["profile:a", "activity:a", "activity:b"]
        );
    }
}

// 產品目前單程序；全域序列化所有出／入籠、選取與啟動恢復。
// 不持有 std::sync::MutexGuard 跨 await；Tauri command future 仍可 Send。
static LIFECYCLE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) async fn lifecycle_guard() -> tokio::sync::MutexGuard<'static, ()> {
    LIFECYCLE.lock().await
}

/// 依同一生命週期順序保存啟動時的回籠預設值，回傳資料操作結果。
pub(crate) async fn set_default_cage_status(
    write: impl std::future::Future<Output = Result<ActivityStatus, String>>,
) -> Result<ActivityStatus, String> {
    let _operation = lifecycle_guard().await;
    write.await
}

use crate::pml::pml2001::api_dto::implementation::ActivityStatus;
use crate::pml::pml2001::api_service::implementation::idle_sessions::{self, IdleWindow};
use crate::pml::pml2001::sql_mapper::IdleChoiceStore;

pub(crate) async fn activity_status(
    store: &impl IdleChoiceStore,
    id: &str,
    window: &impl IdleWindow,
) -> Result<ActivityStatus, String> {
    let _operation = lifecycle_guard().await;
    store.read_choice(id, window.is_open(id)?).await
}

/// 在同一生命週期鎖內完成寫入、取消失效的動作與讀回；持續使用現有生活窗。
pub(crate) async fn change_idle_choice(
    store: &impl IdleChoiceStore,
    id: &str,
    choice: &str,
    window: &impl IdleWindow,
) -> Result<ActivityStatus, String> {
    let _operation = lifecycle_guard().await;
    let outside = window.is_open(id)?;
    store.write_choice(id, choice).await?;
    idle_sessions::reconcile_choice(window, id, choice);
    store.read_choice(id, outside).await
}

pub(crate) async fn change_walk_choice(
    store: &impl IdleChoiceStore,
    id: &str,
    walking: bool,
    window: &impl IdleWindow,
) -> Result<ActivityStatus, String> {
    change_idle_choice(store, id, if walking { "walk" } else { "sit" }, window).await
}

#[cfg(test)]
mod lifecycle_lock_tests {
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
