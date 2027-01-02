//! PML2001 生活窗、回籠與活動的 IPC 包裝。
use crate::common::web::bridge::{fetch, listen, run};
use crate::pml::pml2001::api_service::control::{ActivityAction, ActivityControl, ActivityStatus};
use crate::pml::pml2001::api_service::implementation::StartupRestoreFailure;
use js_sys::{Function, Promise};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = openSavedPet)]
    fn open_saved_pet_js(id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = cageSavedPet)]
    fn cage_saved_pet_js() -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = cageSavedPetById)]
    fn cage_saved_pet_by_id_js(id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = petActivityStatus)]
    fn pet_activity_status_js(id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = setPetWalk)]
    fn set_pet_walk_js(id: &str, walking: bool) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = setPetDefaultCaged)]
    fn set_pet_default_caged_js(id: &str, caged: bool) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = findSavedPet)]
    fn find_saved_pet_js(id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = startupRestoreFailures)]
    fn startup_restore_failures_js() -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = listenStartupRestoreFailures)]
    fn listen_startup_restore_failures_js(callback: &Function) -> Promise;
}

pub(crate) async fn startup_restore_failures() -> Result<Vec<StartupRestoreFailure>, String> {
    fetch(startup_restore_failures_js(), "啟動恢復結果格式錯誤").await
}

/// 訂閱成功後取得快照；事件先到或快照先到皆以 UUID 去重。
pub(crate) async fn listen_startup_restore_failures(
    callback: impl FnMut(StartupRestoreFailure) + 'static,
) -> Result<(), String> {
    listen(listen_startup_restore_failures_js, callback).await
}

pub(crate) async fn cage_saved_pet() -> Result<(), String> {
    run(cage_saved_pet_js()).await
}

/// 以原生 IPC 實作活動控制用例。
pub(crate) struct ActivityBridge;

impl ActivityControl for ActivityBridge {
    async fn query(&self, id: &str) -> Result<ActivityStatus, String> {
        activity_action(id, 0).await
    }

    async fn set_walk(&self, id: &str, enabled: bool) -> Result<ActivityStatus, String> {
        activity_action(id, if enabled { 1 } else { 2 }).await
    }

    async fn command(&self, id: &str, action: ActivityAction) -> Result<(), String> {
        use ActivityAction::*;
        match action {
            Clear => super::implementation::clear(id).await,
            Open => run(open_saved_pet_js(id)).await,
            Cage => run(cage_saved_pet_by_id_js(id)).await,
            Find => run(find_saved_pet_js(id)).await,
            _ => Err("此操作不屬於獨立活動命令".into()),
        }
    }
}

pub(crate) async fn activity_action(id: &str, choice: i8) -> Result<ActivityStatus, String> {
    let promise = match choice {
        1 => set_pet_walk_js(id, true),
        2 => set_pet_walk_js(id, false),
        3 => set_pet_default_caged_js(id, false),
        4 => set_pet_default_caged_js(id, true),
        _ => pet_activity_status_js(id),
    };
    fetch(promise, "活動資料格式錯誤").await
}
