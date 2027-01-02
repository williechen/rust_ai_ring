//! WASM 與原生 IPC 之間的共用轉換，以及不屬於單一功能的視窗與狀態命令。
//!
//! 各功能的 IPC 包裝放在該功能的 `web_service::bridge`，本模組不依賴任何功能。
use crate::common::domain::PetSnapshot;
use js_sys::Function;
use js_sys::Promise;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = listenPetProfile)]
    fn listen_pet_profile_js(callback: &Function) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = isPetWindow)]
    pub(crate) fn is_pet_window() -> bool;
    #[wasm_bindgen(js_namespace = window, js_name = openPetControls)]
    fn open_controls_js() -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = quitPet)]
    fn quit_pet_js() -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = getPetState)]
    fn get_pet_state_js(id: Option<String>) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = listenPetState)]
    fn listen_pet_state_js(callback: &Function) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = showPetContextMenu)]
    fn show_pet_context_menu_js(x: i32, y: i32) -> Promise;
}

/// 將 JavaScript 的錯誤轉換為 Rust 字串。
fn js_error(value: JsValue) -> String {
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}

/// 等待 IPC 完成並回傳原始結果；原生端的拒絕原因以文字回傳。
pub(crate) async fn call(promise: Promise) -> Result<JsValue, String> {
    JsFuture::from(promise).await.map_err(js_error)
}

/// 等待沒有回傳內容的 IPC。
pub(crate) async fn run(promise: Promise) -> Result<(), String> {
    call(promise).await.map(|_| ())
}

/// 等待 IPC 並解析回應；回應格式不符時回傳 `invalid` 說明。
pub(crate) async fn fetch<T: DeserializeOwned>(
    promise: Promise,
    invalid: &str,
) -> Result<T, String> {
    serde_wasm_bindgen::from_value(call(promise).await?).map_err(|_| invalid.to_owned())
}

/// 將 IPC 參數轉為 JavaScript 值；轉換失敗時回傳 `invalid` 說明。
pub(crate) fn encode<T: Serialize + ?Sized>(value: &T, invalid: &str) -> Result<JsValue, String> {
    serde_wasm_bindgen::to_value(value).map_err(|_| invalid.to_owned())
}

/// 訂閱原生事件並略過格式不符的內容；監聽器與應用程式視窗具有相同生命週期。
pub(crate) async fn listen<T: DeserializeOwned>(
    subscribe: impl FnOnce(&Function) -> Promise,
    mut callback: impl FnMut(T) + 'static,
) -> Result<(), String> {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |value| {
        if let Ok(value) = serde_wasm_bindgen::from_value(value) {
            callback(value);
        }
    });
    run(subscribe(closure.as_ref().unchecked_ref())).await?;
    closure.forget();
    Ok(())
}

/// 取得指定寵物的目前狀態；未指定時由原生端決定對象。
pub(crate) async fn get_pet_state(id: Option<String>) -> Result<PetSnapshot, String> {
    let value = call(get_pet_state_js(id)).await?;
    serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string())
}

/// 監聽寵物狀態的變化。
pub(crate) async fn listen_pet_state(
    on_snapshot: impl FnMut(PetSnapshot) + 'static,
) -> Result<(), String> {
    listen(listen_pet_state_js, on_snapshot).await
}

/// 顯示寵物的右鍵選單。
pub(crate) async fn show_pet_context_menu(x: i32, y: i32) -> Result<(), String> {
    run(show_pet_context_menu_js(x, y)).await
}

/// 開啟控制台。
pub(crate) async fn open_controls() -> Result<(), String> {
    run(open_controls_js()).await
}

/// 結束應用程式。
pub(crate) async fn quit_pet() -> Result<(), String> {
    run(quit_pet_js()).await
}

/// 訂閱寵物資料變更；控制台、生活窗與待機外觀共用同一事件。
pub(crate) async fn listen_pet_profile(
    callback: impl FnMut(crate::common::pet::SavedPet) + 'static,
) -> Result<(), String> {
    listen(listen_pet_profile_js, callback).await
}
