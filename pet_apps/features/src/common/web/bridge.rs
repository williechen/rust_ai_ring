use crate::common::domain::PetCommand;
use crate::common::domain::PetSnapshot;
use js_sys::Function;
use js_sys::Promise;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::pcm::pcm2001::api_service::implementation::CreatedPet as SavedPet;
pub use crate::pml::pml2001::api_service::control::ActivityStatus;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window,js_name=loadPetSettings)]
    fn load_pet_settings_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace = window, js_name = scanFilePreview)]
    fn scan_file_preview_js() -> Promise;

    #[wasm_bindgen(js_namespace = window, js_name = runCancellableFileScan)]
    fn run_cancellable_file_scan_js(request_id: &str) -> Promise;

    #[wasm_bindgen(js_namespace = window, js_name = cancelFileScan)]
    fn cancel_file_scan_js(request_id: &str) -> Promise;

    #[wasm_bindgen(js_namespace = window, js_name = runCancellableDuplicateScan)]
    fn run_cancellable_duplicate_scan_js(request_id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=resyncPetSettings)]
    fn resync_pet_settings_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=savePetSettingsChecked)]
    fn save_pet_settings_checked_js(id: &str, profile: JsValue, expected: JsValue) -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=savePetSettings)]
    fn save_pet_settings_js(id: &str, profile: JsValue) -> Promise;

    #[wasm_bindgen(
        js_namespace=window,
        js_name = isPetWindow
    )]
    pub fn is_pet_window() -> bool;

    #[wasm_bindgen(
        js_namespace=window,
        js_name = openPetControls
    )]
    pub fn open_controls_js() -> Promise;

    #[wasm_bindgen(
        js_namespace=window,
        js_name = quitPet
    )]
    pub fn quit_pet_js() -> Promise;

    #[wasm_bindgen(
        js_namespace = window,
        js_name = getPetState
    )]
    fn get_pet_state_js(id: Option<String>) -> Promise;

    #[wasm_bindgen(
        js_namespace = window,
        js_name = sendPetCommand
    )]
    fn send_pet_command_js(command: JsValue, id: Option<String>) -> Promise;

    #[wasm_bindgen(
        js_namespace = window,
        js_name = listenPetState
    )]
    fn listen_pet_state_js(callback: &Function) -> Promise;

    #[wasm_bindgen(
        js_namespace = window,
        js_name = showPetContextMenu
    )]
    fn show_pet_context_menu_js(x: i32, y: i32) -> Promise;

    #[wasm_bindgen(
        js_namespace = window,
        js_name = chatWithPet
    )]
    fn chat_with_pet_js(pet_id: &str, message: &str) -> Promise;

    #[wasm_bindgen(js_namespace = window, js_name = listPets)]
    fn list_pets_js() -> Promise;

    #[wasm_bindgen(js_namespace = window, js_name = createPet)]
    fn create_pet_js(name: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=deletePet)]
    fn delete_pet_js(id: &str, expected_name: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=renamePet)]
    fn rename_pet_js(id: &str, name: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=openSavedPet)]
    fn open_saved_pet_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=cageSavedPet)]
    fn cage_saved_pet_js() -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=cageSavedPetById)]
    fn cage_saved_pet_by_id_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=petCageStatusById)]
    fn pet_cage_status_by_id_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=petActivityStatus)]
    fn pet_activity_status_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=setPetWalk)]
    fn set_pet_walk_js(id: &str, walking: bool) -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=setPetDefaultCaged)]
    fn set_pet_default_caged_js(id: &str, caged: bool) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=findSavedPet)]
    fn find_saved_pet_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=activePet)]
    fn active_pet_js() -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=selectPet)]
    fn select_pet_js(id: &str) -> Promise;

    #[wasm_bindgen(js_namespace=window, js_name=listenPetProfile)]
    fn listen_pet_profile_js(callback: &Function) -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=startupRestoreFailures)]
    fn startup_restore_failures_js() -> Promise;

    #[wasm_bindgen(js_namespace=window,js_name=listenStartupRestoreFailures)]
    fn listen_startup_restore_failures_js(callback: &Function) -> Promise;

}

// 將 JavaScript 的錯誤轉換為 Rust 的字串
fn js_error(value: JsValue) -> String {
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}

// 獲取寵物的當前狀態
pub async fn get_pet_state() -> Result<PetSnapshot, String> {
    get_pet_state_for(None).await
}

pub async fn get_pet_state_for(id: Option<String>) -> Result<PetSnapshot, String> {
    let value = JsFuture::from(get_pet_state_js(id))
        .await
        .map_err(js_error)?;

    serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string())
}

// 發送指令給寵物並獲取更新後的狀態
pub async fn send_pet_command_for(
    command: PetCommand,
    id: Option<String>,
) -> Result<PetSnapshot, String> {
    let command = serde_wasm_bindgen::to_value(&command).map_err(|error| error.to_string())?;

    let value = JsFuture::from(send_pet_command_js(command, id))
        .await
        .map_err(js_error)?;

    serde_wasm_bindgen::from_value(value).map_err(|error| error.to_string())
}

// 監聽寵物狀態的變化
pub async fn listen_pet_state(
    mut on_snapshot: impl FnMut(PetSnapshot) + 'static,
) -> Result<(), String> {
    let callback = Closure::<dyn FnMut(JsValue)>::new(move |value| {
        if let Ok(snapshot) = serde_wasm_bindgen::from_value(value) {
            on_snapshot(snapshot);
        }
    });

    JsFuture::from(listen_pet_state_js(callback.as_ref().unchecked_ref()))
        .await
        .map_err(js_error)?;

    // 事件監聽器與整個寵物應用程式具有相同生命週期。
    callback.forget();

    Ok(())
}

// 顯示寵物的右鍵選單
pub async fn show_pet_context_menu(x: i32, y: i32) -> Result<(), String> {
    JsFuture::from(show_pet_context_menu_js(x, y))
        .await
        .map_err(js_error)?;

    Ok(())
}

// 與寵物進行聊天
pub async fn chat_with_pet(pet_id: &str, message: String) -> Result<String, String> {
    let value = JsFuture::from(chat_with_pet_js(pet_id, &message))
        .await
        .map_err(js_error)?;

    value
        .as_string()
        .ok_or_else(|| "Failed to convert chat_with_pet result to string".to_string())
}

#[derive(Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    pub name: String,
    pub is_directory: bool,
    pub size_bytes: Option<u64>,
    pub modified_at: Option<u64>,
}

#[derive(serde::Deserialize)]
pub struct DirectoryListing {
    pub entries: Vec<DirectoryEntry>,
    pub skipped: usize,
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = browseAuthorizedDirectory)]
    fn browse_authorized_directory_js(path: JsValue) -> Promise;
}

pub async fn browse_authorized_directory(path: &[String]) -> Result<DirectoryListing, String> {
    let path = serde_wasm_bindgen::to_value(path).map_err(|_| "目錄路徑格式不正確")?;
    let result = JsFuture::from(browse_authorized_directory_js(path))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(result).map_err(|_| "目錄清單格式不正確".into())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = previewAuthorizedText)]
    fn preview_authorized_text_js(path: JsValue, name: &str) -> Promise;
}

/// 透過原生 IPC 讀取文字內容；錯誤交由控制台顯示。
pub async fn preview_authorized_text(path: &[String], name: &str) -> Result<String, String> {
    let path = serde_wasm_bindgen::to_value(path).map_err(|_| "目錄路徑格式錯誤")?;
    let value = JsFuture::from(preview_authorized_text_js(path, name))
        .await
        .map_err(js_error)?;
    value.as_string().ok_or_else(|| "文字預覽格式不正確".into())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=createAuthorizedDirectory)]
    fn create_authorized_directory_js(path: JsValue, name: &str) -> Promise;
}

pub async fn create_authorized_directory(path: &[String], name: &str) -> Result<(), String> {
    let path = serde_wasm_bindgen::to_value(path).map_err(|_| "目錄路徑格式錯誤")?;
    JsFuture::from(create_authorized_directory_js(path, name))
        .await
        .map_err(js_error)?;
    Ok(())
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonRow {
    pub original: Vec<String>,
    pub proposed: Vec<String>,
    pub size_bytes: u64,
}

#[derive(Clone, serde::Deserialize)]
pub struct DirectoryComparison {
    pub original: Vec<ComparisonRow>,
    pub organized: Vec<ComparisonRow>,
    pub duplicates: Vec<ComparisonRow>,
    pub skipped: usize,
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = compareAuthorizedDirectory)]
    fn compare_authorized_directory_js(path: JsValue) -> Promise;
}

pub async fn compare_authorized_directory(path: &[String]) -> Result<DirectoryComparison, String> {
    let path = serde_wasm_bindgen::to_value(path).map_err(|_| "目錄路徑格式不正確")?;
    let value = JsFuture::from(compare_authorized_directory_js(path))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "目錄比對格式不正確".into())
}

pub async fn open_controls() -> Result<(), String> {
    JsFuture::from(open_controls_js()).await.map_err(js_error)?;

    Ok(())
}

pub async fn quit_pet() -> Result<(), String> {
    JsFuture::from(quit_pet_js()).await.map_err(js_error)?;

    Ok(())
}

pub async fn create_pet(name: String) -> Result<SavedPet, String> {
    let value = JsFuture::from(create_pet_js(&name))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value)
        .map_err(|_| "建立寵物回應格式錯誤；請重新整理清單確認是否已建立".into())
}

pub async fn rename_pet(id: &str, name: &str) -> Result<SavedPet, String> {
    let value = JsFuture::from(rename_pet_js(id, name))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "寵物更名回應格式錯誤，請重新載入清單".into())
}

pub async fn list_pets() -> Result<Vec<SavedPet>, String> {
    let value = JsFuture::from(list_pets_js()).await.map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "寵物清單格式錯誤".into())
}

pub async fn active_pet() -> Result<Option<SavedPet>, String> {
    let value = JsFuture::from(active_pet_js()).await.map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "生活窗資料格式錯誤".into())
}

pub async fn select_pet(id: &str) -> Result<SavedPet, String> {
    let value = JsFuture::from(select_pet_js(id)).await.map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "選取資料格式錯誤".into())
}

pub async fn listen_pet_profile(
    mut callback: impl FnMut(SavedPet) + 'static,
) -> Result<(), String> {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |v| {
        if let Ok(pet) = serde_wasm_bindgen::from_value(v) {
            callback(pet);
        }
    });
    JsFuture::from(listen_pet_profile_js(closure.as_ref().unchecked_ref()))
        .await
        .map_err(js_error)?;
    closure.forget(); // 監聽器只在此應用程式視窗存活期間有效。
    Ok(())
}

pub async fn startup_restore_failures()
-> Result<Vec<crate::pml::pml2001::api_service::implementation::StartupRestoreFailure>, String> {
    let rows = JsFuture::from(startup_restore_failures_js())
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(rows).map_err(|_| "啟動恢復結果格式錯誤".to_owned())
}

/// 訂閱成功後取得快照；事件先到或快照先到皆以 UUID 去重。
pub async fn listen_startup_restore_failures(
    mut callback: impl FnMut(crate::pml::pml2001::api_service::implementation::StartupRestoreFailure)
    + 'static,
) -> Result<(), String> {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |value| {
        if let Ok(failure) = serde_wasm_bindgen::from_value(value) {
            callback(failure);
        }
    });
    JsFuture::from(listen_startup_restore_failures_js(
        closure.as_ref().unchecked_ref(),
    ))
    .await
    .map_err(js_error)?;
    closure.forget();
    Ok(())
}

pub async fn open_saved_pet(id: &str) -> Result<(), String> {
    JsFuture::from(open_saved_pet_js(id))
        .await
        .map_err(js_error)?;
    Ok(())
}

pub async fn cage_saved_pet() -> Result<(), String> {
    JsFuture::from(cage_saved_pet_js())
        .await
        .map_err(js_error)?;
    Ok(())
}

pub async fn cage_saved_pet_by_id(id: &str) -> Result<(), String> {
    JsFuture::from(cage_saved_pet_by_id_js(id))
        .await
        .map_err(js_error)?;
    Ok(())
}

/// 透過已登錄的 Tauri IPC 指令查詢 SQLite 回籠旗標。
pub async fn pet_cage_status_by_id(id: &str) -> Result<bool, String> {
    let value = JsFuture::from(pet_cage_status_by_id_js(id))
        .await
        .map_err(js_error)?;
    value.as_bool().ok_or_else(|| "回籠狀態回應格式錯誤".into())
}

pub async fn find_saved_pet(id: &str) -> Result<(), String> {
    JsFuture::from(find_saved_pet_js(id))
        .await
        .map_err(js_error)?;
    Ok(())
}

pub struct ActivityBridge;

impl crate::pml::pml2001::api_service::control::ActivityControl for ActivityBridge {
    async fn query(&self, id: &str) -> Result<ActivityStatus, String> {
        activity_action(id, 0).await
    }

    async fn set_walk(&self, id: &str, enabled: bool) -> Result<ActivityStatus, String> {
        activity_action(id, if enabled { 1 } else { 2 }).await
    }

    async fn command(
        &self,
        id: &str,
        action: crate::pml::pml2001::api_service::control::ActivityAction,
    ) -> Result<(), String> {
        use crate::pml::pml2001::api_service::control::ActivityAction::*;
        match action {
            Clear => crate::pml::pml2001::web_service::implementation::clear(id).await,
            Open => open_saved_pet(id).await,
            Cage => cage_saved_pet_by_id(id).await,
            Find => find_saved_pet(id).await,
            Sleep | Wake => {
                let command = if action == Sleep {
                    crate::common::domain::PetCommand::Sleep
                } else {
                    crate::common::domain::PetCommand::Wake
                };
                send_pet_command_for(command, Some(id.to_owned())).await?;
                Ok(())
            }
            _ => Err("此操作不屬於獨立活動命令".into()),
        }
    }
}

pub async fn activity_action(id: &str, choice: i8) -> Result<ActivityStatus, String> {
    let promise = match choice {
        1 => set_pet_walk_js(id, true),
        2 => set_pet_walk_js(id, false),
        3 => set_pet_default_caged_js(id, false),
        4 => set_pet_default_caged_js(id, true),
        _ => pet_activity_status_js(id),
    };
    let value = JsFuture::from(promise).await.map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "活動資料格式錯誤".into())
}

pub async fn load_pet_settings(
    id: &str,
) -> Result<crate::pcm::pcm2001::api_service::profile::PetProfile, String> {
    let value = JsFuture::from(load_pet_settings_js(id))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "設定回應格式錯誤".into())
}

pub async fn save_pet_settings(
    id: &str,
    p: &crate::pcm::pcm2001::api_service::profile::PetProfile,
) -> Result<crate::pcm::pcm2002::api_service::implementation::SettingsSaved, String> {
    let value = serde_wasm_bindgen::to_value(p).map_err(|_| "設定內容格式錯誤")?;
    let value = JsFuture::from(save_pet_settings_js(id, value))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "設定回應格式錯誤".into())
}

pub async fn resync_pet_settings(
    id: &str,
) -> Result<crate::pcm::pcm2002::api_service::implementation::SettingsSaved, String> {
    let value = JsFuture::from(resync_pet_settings_js(id))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "同步回應格式錯誤".into())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=renameAuthorizedEntry)]
    fn rename_authorized_entry_js(path: JsValue, from: &str, to: &str) -> Promise;
}

pub async fn rename_authorized_entry(path: &[String], from: &str, to: &str) -> Result<(), String> {
    let path = serde_wasm_bindgen::to_value(path).map_err(|_| "目錄路徑格式錯誤")?;
    JsFuture::from(rename_authorized_entry_js(path, from, to))
        .await
        .map_err(js_error)?;
    Ok(())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=copyAuthorizedFile)]
    fn copy_authorized_file_js(path: JsValue, from: &str, to: &str) -> Promise;
}

pub async fn copy_authorized_file(path: &[String], from: &str, to: &str) -> Result<(), String> {
    let path = serde_wasm_bindgen::to_value(path).map_err(|_| "目錄路徑格式錯誤")?;
    JsFuture::from(copy_authorized_file_js(path, from, to))
        .await
        .map_err(js_error)?;
    Ok(())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=copyAuthorizedFileToFolder)]
    fn copy_authorized_file_to_folder_js(
        from_path: JsValue,
        from: &str,
        to_path: JsValue,
        to: &str,
    ) -> Promise;
}

pub async fn copy_authorized_file_to_folder(
    from_path: &[String],
    from: &str,
    to_path: &[String],
    to: &str,
) -> Result<(), String> {
    let from_path = serde_wasm_bindgen::to_value(from_path).map_err(|_| "來源路徑格式錯誤")?;
    let to_path = serde_wasm_bindgen::to_value(to_path).map_err(|_| "目的路徑格式錯誤")?;
    JsFuture::from(copy_authorized_file_to_folder_js(
        from_path, from, to_path, to,
    ))
    .await
    .map_err(js_error)?;
    Ok(())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=moveAuthorizedFile)]
    fn move_authorized_file_js(
        from_path: JsValue,
        from: &str,
        to_path: JsValue,
        to: &str,
    ) -> Promise;
}

pub async fn move_authorized_file(
    from_path: &[String],
    from: &str,
    to_path: &[String],
    to: &str,
) -> Result<(), String> {
    let from_path = serde_wasm_bindgen::to_value(from_path).map_err(|_| "來源路徑格式錯誤")?;
    let to_path = serde_wasm_bindgen::to_value(to_path).map_err(|_| "目的路徑格式錯誤")?;
    JsFuture::from(move_authorized_file_js(from_path, from, to_path, to))
        .await
        .map_err(js_error)?;
    Ok(())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=trashAuthorizedFile)]
    fn trash_authorized_file_js(path: JsValue, name: &str) -> Promise;
}

pub async fn trash_authorized_file(path: &[String], name: &str) -> Result<String, String> {
    let path = serde_wasm_bindgen::to_value(path).map_err(|_| "目錄路徑格式錯誤")?;
    let value = JsFuture::from(trash_authorized_file_js(path, name))
        .await
        .map_err(js_error)?;
    value.as_string().ok_or_else(|| "垃圾桶收據格式錯誤".into())
}

pub struct CreationBridge;

impl crate::pcm::pcm2001::api_service::implementation::PetCreation for CreationBridge {
    async fn create(&self, name: String) -> Result<SavedPet, String> {
        create_pet(name).await
    }
    async fn list(&self) -> Result<Vec<SavedPet>, String> {
        list_pets().await
    }
}

pub async fn save_pet_settings_checked(
    id: &str,
    p: &crate::pcm::pcm2001::api_service::profile::PetProfile,
    expected: &crate::pcm::pcm2001::api_service::profile::PetProfile,
) -> Result<crate::pcm::pcm2002::api_service::implementation::SettingsSaved, String> {
    let p = serde_wasm_bindgen::to_value(p).map_err(|_| "設定內容格式錯誤")?;
    let expected = serde_wasm_bindgen::to_value(expected).map_err(|_| "原設定格式錯誤")?;
    let value = JsFuture::from(save_pet_settings_checked_js(id, p, expected))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "設定回應格式錯誤".into())
}

pub async fn delete_pet(id: &str, expected_name: &str) -> Result<(), String> {
    JsFuture::from(delete_pet_js(id, expected_name))
        .await
        .map_err(js_error)?;
    Ok(())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window,js_name=loadIdleSettings)]
    fn load_idle_settings_js(id: &str) -> Promise;
    #[wasm_bindgen(js_namespace=window,js_name=previewIdleAppearance)]
    fn preview_idle_appearance_js(id: &str, input: JsValue) -> Promise;
    #[wasm_bindgen(js_namespace=window,js_name=saveIdleAppearance)]
    fn save_idle_appearance_js(change: JsValue) -> Promise;
    #[wasm_bindgen(js_namespace=window,js_name=getIdleAppearance)]
    fn get_idle_appearance_js() -> Promise;
}

pub async fn load_idle_settings(
    id: &str,
) -> Result<crate::pcm::pcm2002::api_dto::appearance::IdleSettings, String> {
    let value = JsFuture::from(load_idle_settings_js(id))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "外觀設定格式錯誤".into())
}
pub async fn preview_idle_appearance(
    id: &str,
    input: JsValue,
) -> Result<Option<crate::pcm::pcm2002::web_dto::IdleDraft>, String> {
    let value = JsFuture::from(preview_idle_appearance_js(id, input))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "外觀預覽格式錯誤".into())
}
pub async fn save_idle_appearance(
    change: &crate::pcm::pcm2002::api_dto::appearance::ChangeIdle,
) -> Result<crate::pcm::pcm2002::api_dto::appearance::IdleSaved, String> {
    let change = serde_wasm_bindgen::to_value(change).map_err(|_| "外觀儲存格式錯誤")?;
    let value = JsFuture::from(save_idle_appearance_js(change))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "外觀儲存回應格式錯誤".into())
}
pub async fn get_idle_appearance() -> Result<Option<String>, String> {
    let value = JsFuture::from(get_idle_appearance_js())
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "待機外觀讀取格式錯誤".into())
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=previewAuthorizedRestore)]
    fn preview_authorized_restore_js(receipt: &str) -> Promise;
    #[wasm_bindgen(js_namespace=window, js_name=confirmAuthorizedRestore)]
    fn confirm_authorized_restore_js(plan: JsValue) -> Promise;
}
pub(crate) async fn preview_authorized_restore(
    receipt: &str,
) -> Result<crate::fil::fil2001::api_dto::RestorePlan, String> {
    let value = JsFuture::from(preview_authorized_restore_js(receipt))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "還原預覽格式錯誤".into())
}
pub(crate) async fn confirm_authorized_restore(
    plan: &crate::fil::fil2001::api_dto::RestorePlan,
) -> Result<crate::fil::fil2001::api_dto::RestoreResult, String> {
    let payload = serde_wasm_bindgen::to_value(plan).map_err(|_| "還原確認格式錯誤")?;
    let value = JsFuture::from(confirm_authorized_restore_js(payload))
        .await
        .map_err(js_error)?;
    serde_wasm_bindgen::from_value(value).map_err(|_| "還原結果格式錯誤".into())
}

/// 讀取原生掃描預覽的呈現資料。
pub(crate) async fn scan_file_preview()
-> Result<crate::fil::fil2001::web_ui::scan::FileScanView, ()> {
    let value = JsFuture::from(scan_file_preview_js())
        .await
        .map_err(|_| ())?;
    serde_wasm_bindgen::from_value(value).map_err(|_| ())
}

/// 讀取原生重複檔案掃描的呈現資料。
pub(crate) async fn run_cancellable_duplicate_scan(
    request_id: &str,
) -> Result<Option<crate::fil::fil2001::web_ui::duplicate::DuplicatePreviewView>, ()> {
    let value = JsFuture::from(run_cancellable_duplicate_scan_js(request_id))
        .await
        .map_err(|_| ())?;
    serde_wasm_bindgen::from_value(value).map_err(|_| ())
}

pub(crate) async fn run_cancellable_file_scan(
    request_id: &str,
) -> Result<Option<crate::fil::fil2001::web_ui::scan::FileScanView>, ()> {
    let value = JsFuture::from(run_cancellable_file_scan_js(request_id))
        .await
        .map_err(|_| ())?;
    serde_wasm_bindgen::from_value(value).map_err(|_| ())
}

pub(crate) async fn cancel_file_scan(request_id: &str) -> Result<bool, ()> {
    JsFuture::from(cancel_file_scan_js(request_id))
        .await
        .map_err(|_| ())?
        .as_bool()
        .ok_or(())
}
