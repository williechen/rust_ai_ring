use crate::pcm::pcm2001::api_router::store::PetStore;
use crate::pcm::pcm2001::api_router::store::SavedPet;
use crate::pml::pml2001::api_service::implementation::persist_then_apply;
#[cfg(test)]
use crate::pwb::pwb2001::api_service::position::centered_position;
use crate::pwb::pwb2001::api_service::recovery::{RecoveryWindow, recover};
use crate::pwb::pwb2001::api_service::runtime::{Runtime, RuntimeWindow};
#[cfg(test)]
use tauri::{PhysicalRect, PhysicalSize};

use crate::common::domain::PetCommand;
use crate::common::domain::PetSnapshot;
use tauri::Emitter;
use tauri::Manager;
#[cfg(test)]
use tauri::PhysicalPosition;
use tauri::State;

pub(crate) fn label(id: &str) -> Result<String, String> {
    let id = uuid::Uuid::parse_str(id).map_err(|_| "寵物ID格式錯誤")?;
    Ok(format!("pet-{}", id.simple()))
}

pub(crate) fn pet_id_from_window_label(window_label: &str) -> Option<String> {
    window_label
        .strip_prefix("pet-")
        .and_then(|raw| uuid::Uuid::parse_str(raw).ok())
        .map(|id| id.to_string())
}

pub fn open(app: &tauri::AppHandle, pet: &SavedPet) -> Result<(), String> {
    let name = label(&pet.id)?;
    let runtime = app.state::<Runtime>();
    // 同 ID 開窗序列化；只有準備完成、已顯示的生活窗可以被聚焦。
    let mut machines = runtime.machines.lock().map_err(|_| "寵物狀態無法使用")?;
    if let Some(window) = app.get_webview_window(&name) {
        if window.is_visible().map_err(|e| e.to_string())? {
            window.set_focus().map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let count = machines.len();
    let instance = uuid::Uuid::new_v4();
    machines.insert(pet.id.clone(), RuntimeWindow::new(instance));
    let result = tauri::WebviewWindowBuilder::new(
        app,
        &name,
        tauri::WebviewUrl::App(
            format!("index.html?view=pet&pet_id={}&instance={instance}", pet.id).into(),
        ),
    )
    .title(&pet.name)
    .inner_size(200.0, 200.0)
    .position(
        80.0 + (count % 4) as f64 * 220.0,
        80.0 + (count / 4) as f64 * 220.0,
    )
    .resizable(false)
    .decorations(false)
    .transparent(true)
    // WebView 透明之外，原生視窗底色也須透明，避免首次顯示時露出預設白底。
    .background_color(tauri::window::Color(0, 0, 0, 0))
    .visible(false)
    .always_on_top(true)
    .shadow(false)
    .build();
    let window = match result {
        Ok(window) => window,
        Err(error) => {
            machines.remove(&pet.id);
            return Err(error.to_string());
        }
    };
    drop(machines);
    let (window_app, id) = (app.clone(), pet.id.clone());
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            finish_close(&window_app, &id, instance);
        }
    });
    // 僅真正建立新生活窗後啟動；既有窗 show/focus 早退不重複 spawn。
    crate::config::native::roam::start_idle(app.clone(), &pet.id);
    crate::config::native::roam::spawn_for_pet(app.clone(), name);
    Ok(())
}

pub fn dispatch_and_emit(
    app: &tauri::AppHandle,
    id: &str,
    command: PetCommand,
) -> Result<PetSnapshot, String> {
    let snapshot = app.state::<Runtime>().dispatch(id, command)?;
    app.emit(
        "saved-pet-state",
        serde_json::json!({"id":id,"snapshot":snapshot}),
    )
    .map_err(|e| e.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub fn present_pet_life_window(window: tauri::WebviewWindow) -> Result<(), String> {
    if pet_id_from_window_label(window.label()).is_none() {
        return Err("僅生活窗可回報畫面就緒".into());
    }
    window.show().map_err(|error| error.to_string())
}

/// 由目前生活窗回報失敗，通知控制台顯示相同視窗的回籠操作。
#[tauri::command]
pub async fn report_pet_life_window_failure(
    window: tauri::WebviewWindow,
    instance: uuid::Uuid,
) -> Result<(), String> {
    let id = pet_id_from_window_label(window.label()).ok_or("僅生活窗可回報顯示失敗")?;
    let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    let app = window.app_handle();
    let control = app.get_webview_window("main").ok_or("控制台不存在")?;
    app.state::<Runtime>().report_failure(&id, instance)?;
    control.show().map_err(|error| error.to_string())?;
    let name = window.title().unwrap_or_else(|_| "寵物".into());
    app.emit_to(
        "main",
        "pet-life-present-failed",
        serde_json::json!({ "id": id, "instance": instance, "name": name }),
    )
    .map_err(|error| error.to_string())?;
    let _ = control.set_focus();
    Ok(())
}

/// 從控制台回籠曾顯示失敗的那次開窗，過期提示無法影響新視窗。
#[tauri::command]
pub async fn recover_pet_life_window(
    id: String,
    instance: uuid::Uuid,
    window: tauri::WebviewWindow,
    store: State<'_, PetStore>,
) -> Result<(), String> {
    if window.label() != "main" {
        return Err("僅控制台可回籠顯示失敗的生活窗".into());
    }
    let app = window.app_handle();
    crate::pml::pml2001::api_service::life_window::close_life_window(&*store, &id, || {
        app.state::<Runtime>().require_recovery(&id, instance)?;
        close_window(app, &id)
    })
    .await
}

#[tauri::command]
pub async fn saved_pet_profile(id: String, store: State<'_, PetStore>) -> Result<SavedPet, String> {
    store.profile(&id).await
}

#[tauri::command]
pub fn get_saved_pet_state(id: String, runtime: State<'_, Runtime>) -> Result<PetSnapshot, String> {
    runtime.snapshot(&id)
}

#[tauri::command]
pub fn send_saved_pet_command(
    id: String,
    command: PetCommand,
    app: tauri::AppHandle,
) -> Result<PetSnapshot, String> {
    dispatch_and_emit(&app, &id, command)
}

#[tauri::command]
pub async fn open_saved_pet(
    id: String,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<(), String> {
    crate::pml::pml2001::api_service::life_window::open_life_window(&*store, &id, |pet| {
        open(&app, pet)
    })
    .await
}

#[tauri::command]
pub async fn cage_saved_pet(
    id: String,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<(), String> {
    cage_with_store(&app, &store, &id).await
}

pub async fn cage_with_store(
    app: &tauri::AppHandle,
    store: &PetStore,
    id: &str,
) -> Result<(), String> {
    crate::pml::pml2001::api_service::life_window::close_life_window(store, id, || {
        close_window(app, id)
    })
    .await
}

fn close_window(app: &tauri::AppHandle, id: &str) -> Result<(), String> {
    let instance = app.state::<Runtime>().instance(id);
    if let Some(window) = app.get_webview_window(&label(id)?) {
        window.destroy().map_err(|e| e.to_string())?;
    }
    if let Some(instance) = instance {
        finish_close(app, id, instance);
    } else {
        app.state::<Runtime>().remove(id);
    }
    Ok(())
}

fn finish_close(app: &tauri::AppHandle, id: &str, instance: uuid::Uuid) {
    if app.state::<Runtime>().remove_instance(id, instance) {
        if let Err(error) = app.emit_to(
            "main",
            "pet-life-closed",
            serde_json::json!({ "id": id, "instance": instance }),
        ) {
            eprintln!("無法更新控制台的生活窗狀態：{error}");
        }
    }
}

#[tauri::command]
pub async fn set_pet_default_caged(
    id: String,
    caged: bool,
    store: State<'_, PetStore>,
) -> Result<crate::pml::pml2001::api_dto::implementation::ActivityStatus, String> {
    crate::pml::pml2001::api_service::life_window::set_default_cage_status(
        store.set_default_caged(&id, caged),
    )
    .await
}

#[tauri::command]
pub async fn find_saved_pet(
    id: String,
    app: tauri::AppHandle,
    store: State<'_, PetStore>,
) -> Result<(), String> {
    crate::pml::pml2001::api_service::life_window::find_life_window(&*store, &id, || {
        focus_life_window(&app, &id)
    })
    .await
}

fn focus_life_window(app: &tauri::AppHandle, id: &str) -> Result<(), String> {
    let name = label(id)?;
    let window = app.get_webview_window(&name).ok_or("寵物尚未出籠")?;
    if !window.is_visible().map_err(|error| error.to_string())? {
        return Err("生活窗尚在載入，請稍後再試，或回籠後重試".into());
    }
    crate::pml::pml2001::api_service::implementation::roam::stop_for_pet(&name);
    let result = recover(&LifeWindowRecovery(&window));
    crate::config::native::roam::spawn_for_pet(app.clone(), name);
    result.map_err(|e| format!("找回寵物失敗：{e}"))
}

struct LifeWindowRecovery<'a>(&'a tauri::WebviewWindow);

impl RecoveryWindow for LifeWindowRecovery<'_> {
    fn primary_work_area(&self) -> Result<Option<tauri::PhysicalRect<i32, u32>>, String> {
        self.0
            .primary_monitor()
            .map(|monitor| monitor.map(|monitor| monitor.work_area().clone()))
            .map_err(|error| error.to_string())
    }

    fn outer_size(&self) -> Result<tauri::PhysicalSize<u32>, String> {
        self.0.outer_size().map_err(|error| error.to_string())
    }

    fn set_position(&self, position: tauri::PhysicalPosition<i32>) -> Result<(), String> {
        self.0
            .set_position(position)
            .map_err(|error| error.to_string())
    }

    fn unminimize(&self) -> Result<(), String> {
        self.0.unminimize().map_err(|error| error.to_string())
    }

    fn show(&self) -> Result<(), String> {
        self.0.show().map_err(|error| error.to_string())
    }

    fn focus(&self) -> Result<(), String> {
        self.0.set_focus().map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::pwb::pwb2001::api_router::windows::*;

    #[test]
    fn close_event_accepts_only_uuid_pet_windows() {
        let id = uuid::Uuid::new_v4();
        assert_eq!(
            pet_id_from_window_label(&format!("pet-{}", id.simple())),
            Some(id.to_string())
        );
        assert_eq!(pet_id_from_window_label("main"), None);
        assert_eq!(pet_id_from_window_label("pet-invalid"), None);
        assert_eq!(pet_id_from_window_label("pet-../../x"), None);
    }

    #[test]
    fn more_than_two_pet_states_are_independent_and_caging_is_local() {
        let runtime = Runtime::default();
        for id in ["one", "two", "three"] {
            runtime
                .machines
                .lock()
                .unwrap()
                .insert(id.into(), RuntimeWindow::new(uuid::Uuid::new_v4()));
        }
        let before_two = runtime.snapshot("two").unwrap();
        let before_three = runtime.snapshot("three").unwrap();
        runtime
            .dispatch("one", crate::common::domain::PetCommand::Sleep)
            .unwrap();
        assert_eq!(runtime.snapshot("two").unwrap(), before_two);
        assert_eq!(runtime.snapshot("three").unwrap(), before_three);
        runtime.remove("one");
        assert!(runtime.snapshot("one").is_err());
        assert!(runtime.snapshot("two").is_ok());
        assert!(runtime.snapshot("three").is_ok());
    }

    #[test]
    fn window_labels_are_derived_from_each_uuid_not_a_two_window_limit() {
        let labels: std::collections::HashSet<_> = (0..12)
            .map(|_| label(&uuid::Uuid::new_v4().to_string()).unwrap())
            .collect();
        assert_eq!(labels.len(), 12);
        assert!(label("../invalid").is_err());
    }

    #[test]
    fn find_position_respects_primary_work_area_and_negative_origins() {
        let area = PhysicalRect {
            position: PhysicalPosition { x: -1920, y: -100 },
            size: PhysicalSize {
                width: 1920,
                height: 1080,
            },
        };
        assert_eq!(
            centered_position(
                &area,
                PhysicalSize {
                    width: 200,
                    height: 200
                }
            ),
            PhysicalPosition { x: -1060, y: 340 }
        );
        assert_eq!(
            centered_position(
                &area,
                PhysicalSize {
                    width: 2500,
                    height: 1200
                }
            ),
            PhysicalPosition { x: -1920, y: -100 }
        );
    }
}
