//! PCM2002 寵物設定與待機外觀的 IPC 包裝。
use crate::common::web::bridge::{encode, fetch};
use crate::pcm::common::profile::PetProfile;
use crate::pcm::pcm2002::api_dto::appearance::{ChangeIdle, IdleSaved, IdleSettings};
use crate::pcm::pcm2002::api_service::implementation::SettingsSaved;
use crate::pcm::pcm2002::web_dto::IdleDraft;
use js_sys::Promise;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = resyncPetSettings)]
    fn resync_pet_settings_js(id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = savePetSettingsChecked)]
    fn save_pet_settings_checked_js(id: &str, profile: JsValue, expected: JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = loadIdleSettings)]
    fn load_idle_settings_js(id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = previewIdleAppearance)]
    fn preview_idle_appearance_js(id: &str, input: JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = saveIdleAppearance)]
    fn save_idle_appearance_js(change: JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = getIdleAppearance)]
    fn get_idle_appearance_js() -> Promise;
}

/// 僅在目前設定仍等於 `expected` 時儲存，避免覆蓋他處的修改。
pub(crate) async fn save_pet_settings_checked(
    id: &str,
    profile: &PetProfile,
    expected: &PetProfile,
) -> Result<SettingsSaved, String> {
    let profile = encode(profile, "設定內容格式錯誤")?;
    let expected = encode(expected, "原設定格式錯誤")?;
    fetch(
        save_pet_settings_checked_js(id, profile, expected),
        "設定回應格式錯誤",
    )
    .await
}

pub(crate) async fn resync_pet_settings(id: &str) -> Result<SettingsSaved, String> {
    fetch(resync_pet_settings_js(id), "同步回應格式錯誤").await
}

pub(crate) async fn load_idle_settings(id: &str) -> Result<IdleSettings, String> {
    fetch(load_idle_settings_js(id), "外觀設定格式錯誤").await
}

pub(crate) async fn preview_idle_appearance(
    id: &str,
    input: JsValue,
) -> Result<Option<IdleDraft>, String> {
    fetch(preview_idle_appearance_js(id, input), "外觀預覽格式錯誤").await
}

pub(crate) async fn save_idle_appearance(change: &ChangeIdle) -> Result<IdleSaved, String> {
    let change = encode(change, "外觀儲存格式錯誤")?;
    fetch(save_idle_appearance_js(change), "外觀儲存回應格式錯誤").await
}

pub(crate) async fn get_idle_appearance() -> Result<Option<String>, String> {
    fetch(get_idle_appearance_js(), "待機外觀讀取格式錯誤").await
}
