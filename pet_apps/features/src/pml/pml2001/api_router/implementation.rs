use crate::config::native::roam::Desktop;
use crate::pcm::pcm2001::api_router::store::PetStore;
use crate::pml::pml2001::api_dto::implementation::{ActivityStatus, IdleStatus};
use crate::pml::pml2001::api_service::{implementation::idle_sessions, life_window};
use tauri::State;

#[tauri::command]
pub(crate) async fn pet_idle_status(
    id: String,
    store: State<'_, PetStore>,
) -> Result<IdleStatus, String> {
    idle_sessions::read(&*store, &id).await
}

#[tauri::command]
pub(crate) async fn set_pet_idle_choice(
    id: String,
    choice: String,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<ActivityStatus, String> {
    life_window::change_idle_choice(&*store, &id, &choice, &Desktop(app)).await
}

#[tauri::command]
pub(crate) async fn set_pet_walk(
    id: String,
    walking: bool,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<ActivityStatus, String> {
    life_window::change_walk_choice(&*store, &id, walking, &Desktop(app)).await
}

#[tauri::command]
pub(crate) async fn pet_activity_status(
    id: String,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<ActivityStatus, String> {
    life_window::activity_status(&*store, &id, &Desktop(app)).await
}

#[cfg(feature = "e2e-tests")]
#[tauri::command]
pub(crate) async fn advance_pet_idle_clock(
    id: String,
    seconds: u64,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<IdleStatus, String> {
    if std::env::var("RING_TEST_CLOCK").ok().as_deref() != Some("1") {
        return Err("測試時鐘未啟用".into());
    }
    idle_sessions::advance(&*store, &Desktop(app), &id, seconds).await
}
