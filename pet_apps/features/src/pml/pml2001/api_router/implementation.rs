use crate::pml::pml2001::api_dto::implementation::{ActivityStatus, IdleStatus};
use crate::pml::pml2001::api_service::implementation::idle_sessions;
use crate::pml::pml2001::api_service::life_window::{self, LifeDesktops};
use crate::pml::pml2001::sql_service::store::ActivityStore;
use tauri::{Manager, State};

#[tauri::command]
pub(crate) async fn pet_idle_status(
    id: String,
    store: State<'_, ActivityStore>,
) -> Result<IdleStatus, String> {
    idle_sessions::read(&*store, &id).await
}

#[tauri::command]
pub(crate) async fn set_pet_idle_choice(
    id: String,
    choice: String,
    app: tauri::AppHandle,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<ActivityStatus, String> {
    life_window::change_idle_choice(&*store, &id, &choice, (desktops.0)(app).as_ref()).await
}

#[tauri::command]
pub(crate) async fn set_pet_walk(
    id: String,
    walking: bool,
    app: tauri::AppHandle,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<ActivityStatus, String> {
    life_window::change_walk_choice(&*store, &id, walking, (desktops.0)(app).as_ref()).await
}

#[tauri::command]
pub(crate) async fn pet_activity_status(
    id: String,
    app: tauri::AppHandle,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<ActivityStatus, String> {
    life_window::activity_status(&*store, &id, (desktops.0)(app).as_ref()).await
}

#[tauri::command]
pub(crate) async fn set_pet_default_caged(
    id: String,
    caged: bool,
    store: State<'_, ActivityStore>,
) -> Result<ActivityStatus, String> {
    life_window::set_default_cage_status(store.set_default_caged(&id, caged)).await
}

#[tauri::command]
pub(crate) async fn open_saved_pet(
    id: String,
    app: tauri::AppHandle,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<(), String> {
    let desktop = (desktops.0)(app);
    life_window::open_life_window(&*store, &id, |pet| desktop.open(pet)).await
}

#[tauri::command]
pub(crate) async fn cage_saved_pet(
    id: String,
    app: tauri::AppHandle,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<(), String> {
    let desktop = (desktops.0)(app);
    life_window::close_life_window(&*store, &id, || desktop.close(&id)).await
}

#[tauri::command]
pub(crate) async fn find_saved_pet(
    id: String,
    app: tauri::AppHandle,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<(), String> {
    let desktop = (desktops.0)(app);
    life_window::find_life_window(&*store, &id, || desktop.focus(&id)).await
}

/// 從控制台回籠曾顯示失敗的那次開窗，過期提示無法影響新視窗。
#[tauri::command]
pub(crate) async fn recover_pet_life_window(
    id: String,
    instance: uuid::Uuid,
    window: tauri::WebviewWindow,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<(), String> {
    if window.label() != "main" {
        return Err("僅控制台可回籠顯示失敗的生活窗".into());
    }
    let desktop = (desktops.0)(window.app_handle().clone());
    life_window::close_life_window(&*store, &id, || {
        desktop.require_recovery(&id, instance)?;
        desktop.close(&id)
    })
    .await
}

#[cfg(feature = "e2e-tests")]
#[tauri::command]
pub(crate) async fn advance_pet_idle_clock(
    id: String,
    seconds: u64,
    app: tauri::AppHandle,
    desktops: State<'_, LifeDesktops>,
    store: State<'_, ActivityStore>,
) -> Result<IdleStatus, String> {
    if std::env::var("RING_TEST_CLOCK").ok().as_deref() != Some("1") {
        return Err("測試時鐘未啟用".into());
    }
    idle_sessions::advance(&*store, (desktops.0)(app).as_ref(), &id, seconds).await
}
