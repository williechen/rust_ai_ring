//! PCM2001 寵物清單、建立、選取與刪除的原生入口。
use crate::common::lifecycle::lifecycle_guard;
use crate::common::pet::SavedPet;
use crate::common::window_label::life_window_label;
use crate::pcm::pcm2001::api_router::store::PetStore;
use tauri::{Emitter, Manager, State};

/// 刪除寵物後清理其執行狀態；由組裝入口接到 PWB2001。
pub(crate) struct DeletedPetCleanup(pub(crate) fn(&tauri::AppHandle, &str));

#[tauri::command]
pub(crate) async fn delete_pet(
    id: String,
    expected_name: String,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
    cleanup: State<'_, DeletedPetCleanup>,
) -> Result<(), String> {
    let _operation = lifecycle_guard().await;
    let label = life_window_label(&id)?;
    if app.get_webview_window(&label).is_some() {
        return Err("請先在互動將寵物回籠，再刪除".into());
    }
    store.delete_closed_profile(&id, &expected_name).await?;
    (cleanup.0)(&app, &id);
    Ok(())
}

#[tauri::command]
pub(crate) async fn create_pet(
    name: String,
    store: State<'_, PetStore>,
) -> Result<SavedPet, String> {
    store.create(&name).await
}

#[tauri::command]
pub(crate) async fn list_pets(store: State<'_, PetStore>) -> Result<Vec<SavedPet>, String> {
    store.list().await
}

#[tauri::command]
pub(crate) async fn active_pet(
    store: State<'_, PetStore>,
    app: tauri::AppHandle,
) -> Result<Option<SavedPet>, String> {
    for pet in store.list().await? {
        if app
            .get_webview_window(&life_window_label(&pet.id)?)
            .is_some()
        {
            return Ok(Some(pet));
        }
    }
    Ok(None)
}

#[tauri::command]
pub(crate) async fn select_pet(
    id: String,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<SavedPet, String> {
    let _operation = lifecycle_guard().await;
    let saved = store.select(&id).await?;
    app.emit("pet-profile-changed", &saved)
        .map_err(|_| "選取已儲存，通知失敗，請重新載入生活窗".to_owned())?;
    Ok(saved)
}

#[tauri::command]
pub(crate) async fn saved_pet_profile(
    id: String,
    store: State<'_, PetStore>,
) -> Result<SavedPet, String> {
    store.profile(&id).await
}
