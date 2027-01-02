//! PCM2001 寵物建立、清單與選取的 IPC 包裝。
use crate::common::pet::SavedPet;
use crate::common::web::bridge::{fetch, run};
use crate::pcm::pcm2001::api_service::implementation::PetCreation;
use js_sys::Promise;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = listPets)]
    fn list_pets_js() -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = createPet)]
    fn create_pet_js(name: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = deletePet)]
    fn delete_pet_js(id: &str, expected_name: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = activePet)]
    fn active_pet_js() -> Promise;
}

pub(crate) async fn create_pet(name: String) -> Result<SavedPet, String> {
    fetch(
        create_pet_js(&name),
        "建立寵物回應格式錯誤；請重新整理清單確認是否已建立",
    )
    .await
}

pub(crate) async fn list_pets() -> Result<Vec<SavedPet>, String> {
    fetch(list_pets_js(), "寵物清單格式錯誤").await
}

pub(crate) async fn active_pet() -> Result<Option<SavedPet>, String> {
    fetch(active_pet_js(), "生活窗資料格式錯誤").await
}

pub(crate) async fn delete_pet(id: &str, expected_name: &str) -> Result<(), String> {
    run(delete_pet_js(id, expected_name)).await
}

/// 以原生 IPC 實作建立寵物用例。
pub(crate) struct CreationBridge;

impl PetCreation for CreationBridge {
    async fn create(&self, name: String) -> Result<SavedPet, String> {
        create_pet(name).await
    }
    async fn list(&self) -> Result<Vec<SavedPet>, String> {
        list_pets().await
    }
}
