use crate::common::lifecycle::lifecycle_guard;
use crate::pml::pml2001::sql_mapper::LifeWindowStore;

/// 生活窗的原生操作；由組裝入口接到 PWB2001。
pub(crate) trait LifeDesktop: IdleWindow + Send {
    /// 開啟生活窗；僅真正建立新視窗時啟動背景活動。
    fn open(&self, pet: &crate::common::pet::SavedPet) -> Result<(), String>;
    fn close(&self, id: &str) -> Result<(), String>;
    /// 找回既有生活窗。
    fn focus(&self, id: &str) -> Result<(), String>;
    /// 只接受曾回報顯示失敗的那次開窗。
    fn require_recovery(&self, id: &str, instance: uuid::Uuid) -> Result<(), String>;
}

/// 依應用程式取得生活窗操作。
pub(crate) struct LifeDesktops(pub(crate) fn(tauri::AppHandle) -> Box<dyn LifeDesktop>);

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

/// 停止指定寵物的自然活動與散步；生活窗移除時呼叫。
pub(crate) fn stop_tasks(id: &str) {
    idle_sessions::remove(id);
    if let Ok(label) = crate::common::window_label::life_window_label(id) {
        crate::pml::pml2001::api_service::implementation::roam::stop_for_pet(&label);
    }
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
    window: &(impl IdleWindow + ?Sized),
) -> Result<ActivityStatus, String> {
    let _operation = lifecycle_guard().await;
    store.read_choice(id, window.is_open(id)?).await
}

/// 在同一生命週期鎖內完成寫入、取消失效的動作與讀回；持續使用現有生活窗。
pub(crate) async fn change_idle_choice(
    store: &impl IdleChoiceStore,
    id: &str,
    choice: &str,
    window: &(impl IdleWindow + ?Sized),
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
    window: &(impl IdleWindow + ?Sized),
) -> Result<ActivityStatus, String> {
    change_idle_choice(store, id, if walking { "walk" } else { "sit" }, window).await
}
