//! PCM2003 寵物聊天的 IPC 包裝。
use crate::common::web::bridge::call;
use js_sys::Promise;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = chatWithPet)]
    fn chat_with_pet_js(pet_id: &str, message: &str) -> Promise;
}

pub(crate) async fn chat_with_pet(pet_id: &str, message: String) -> Result<String, String> {
    call(chat_with_pet_js(pet_id, &message))
        .await?
        .as_string()
        .ok_or_else(|| "Failed to convert chat_with_pet result to string".to_string())
}
