//! PCM2003 寵物對話的原生入口。
use crate::common::pet::PetProfiles;
use ai_core::{ChatModel, ChatRequest};
use std::sync::Arc;

/// 對話模型，以及由組裝入口注入的寵物資料與回應後活動。
pub(crate) struct AiState {
    pub(crate) model: Arc<dyn ChatModel>,
    pub(crate) profiles: Arc<dyn PetProfiles>,
    /// 取得回覆後重設該寵物的自然活動。
    pub(crate) replied: fn(tauri::AppHandle, &str) -> Result<(), String>,
}

/// 與指定寵物對話；模型回應前後都核對寵物仍存在。
#[tauri::command]
pub(crate) async fn chat_with_pet(
    message: String,
    pet_id: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, AiState>,
) -> Result<String, String> {
    state.profiles.find(&pet_id).await?;
    if message.trim().is_empty() || message.len() > 4096 {
        return Err("訊息須為1至4096位元組".into());
    }
    let response = state
        .model
        .chat(ChatRequest::new(message))
        .await
        .map_err(|error| error.to_string())?;
    {
        let _operation = crate::common::lifecycle::lifecycle_guard().await;
        state.profiles.find(&pet_id).await?;
        (state.replied)(app, &pet_id)?;
    }
    Ok(response.text)
}
