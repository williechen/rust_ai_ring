use crate::pcm::common::name::normalize_new_pet_name;
use crate::pml::pml2001::api_router::implementation as idle;
use crate::pml::pml2001::api_service::implementation::StartupRestoreFailure;

use crate::common::domain::PetCommand;
use crate::common::domain::PetMachine;
use crate::common::domain::PetSnapshot;
use ai_core::ChatRequest;
use ai_core::MockChatModel;

use std::sync::Arc;
use std::sync::Mutex;
use tauri::Emitter;
use tauri::Manager;
use tauri::State;

use crate::pcm::pcm2003::api_router::chat::AiState;
use crate::pml::pml2001::api_service::implementation::roam::roam_enabled_value;
use crate::scm::scm2001::api_service::menu_scope::control_menu_pet_id;

// 派發寵物指令並更新狀態
pub(crate) fn dispatch_pet_command(
    app: &tauri::AppHandle,
    pet: &Mutex<PetMachine>,
    command: PetCommand,
) -> Result<PetSnapshot, String> {
    let snapshot = {
        let mut pet = pet
            .lock()
            .map_err(|_| "pet state lock poisoned".to_string())?;

        pet.dispatch(command).map_err(|error| error.to_string())?
    };

    app.emit("pet://state-changed", snapshot)
        .map_err(|error| error.to_string())?;

    Ok(snapshot)
}

pub(crate) fn authorized_root()
-> Result<crate::fil::fil2001::api_router::organizer::AuthorizedRoot, String> {
    let path =
        std::env::var("PET_AUTHORIZED_ROOT").map_err(|_| "尚未設定授權掃描目錄".to_string())?;
    crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(path)
        .map_err(|e| format!("無法使用授權掃描目錄：{e}"))
}

pub(crate) fn roam_enabled() -> bool {
    let value = std::env::var("PET_ENABLE_ROAM").ok();
    roam_enabled_value(value.as_deref())
}

// 取得寵物狀態
#[tauri::command]
pub(crate) fn get_pet_state(pet: State<'_, Mutex<PetMachine>>) -> Result<PetSnapshot, String> {
    let pet = pet.lock().map_err(|_| "pet state unavailable")?;
    Ok(pet.snapshot())
}

// 寵物指令
#[tauri::command]
pub(crate) fn send_pet_command(
    app: tauri::AppHandle,
    pet: State<'_, Mutex<PetMachine>>,
    command: PetCommand,
) -> Result<PetSnapshot, String> {
    dispatch_pet_command(&app, pet.inner(), command)
}

// 與寵物進行聊天
#[tauri::command]
pub(crate) async fn chat_with_pet(
    message: String,
    pet_id: String,
    app: tauri::AppHandle,
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
    state: tauri::State<'_, AiState>,
) -> Result<String, String> {
    store.profile(&pet_id).await?;
    if message.trim().is_empty() || message.len() > 4096 {
        return Err("訊息須為1至4096位元組".into());
    }
    let response = state
        .model
        .chat(ChatRequest::new(message))
        .await
        .map_err(|error| error.to_string())?;
    {
        let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
        store.profile(&pet_id).await?;
        crate::pml::pml2001::api_service::implementation::idle_sessions::response(
            &roam::Desktop(app),
            &pet_id,
        )?;
    }
    Ok(response.text)
}

pub(crate) fn authorized_browser_root()
-> Result<crate::fil::fil2001::api_router::organizer::AuthorizedRoot, String> {
    let configured = std::env::var_os("PET_AUTHORIZED_ROOT").ok_or("尚未設定授權目錄")?;
    let absolute = std::path::absolute(configured).map_err(|_| "授權目錄無效")?;
    let root = crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&absolute)
        .map_err(|_| "授權目錄無法使用")?;
    if root.path() != absolute {
        return Err("授權目錄不可使用符號連結".into());
    }
    Ok(root)
}

#[tauri::command]
pub(crate) async fn browse_authorized_directory(
    path: Vec<String>,
) -> Result<crate::fil::fil2001::api_router::browser::DirectoryListing, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::browse(&authorized_browser_root()?, &path)
    })
    .await
    .map_err(|_| "目錄讀取工作中斷")?
}

/// 接收主控制台請求，於背景工作唯讀開啟授權文字檔。
#[tauri::command]
pub(crate) async fn preview_authorized_text(
    window: tauri::WebviewWindow,
    path: Vec<String>,
    name: String,
) -> Result<String, String> {
    if window.label() != "main" {
        return Err("請從控制台開啟檔案預覽".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_service::text_preview::read(
            &authorized_browser_root()?,
            &path,
            &name,
        )
    })
    .await
    .map_err(|_| "文字預覽工作中斷")?
}

#[tauri::command]
pub(crate) async fn create_authorized_directory(
    path: Vec<String>,
    name: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::create_directory(
            &authorized_browser_root()?,
            &path,
            &name,
        )
    })
    .await
    .map_err(|_| "建立資料夾工作中斷")?
}

#[tauri::command]
pub(crate) async fn rename_authorized_entry(
    path: Vec<String>,
    from: String,
    to: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::rename_entry(
            &authorized_browser_root()?,
            &path,
            &from,
            &to,
        )
    })
    .await
    .map_err(|_| "重新命名工作中斷")?
}

#[tauri::command]
pub(crate) async fn copy_authorized_file(
    path: Vec<String>,
    from: String,
    to: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::copy_file(
            &authorized_browser_root()?,
            &path,
            &from,
            &to,
        )
    })
    .await
    .map_err(|_| "複製檔案工作中斷")?
}

#[tauri::command]
pub(crate) async fn copy_authorized_file_to_folder(
    from_path: Vec<String>,
    from: String,
    to_path: Vec<String>,
    to: String,
) -> Result<(), String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::copy_file_to_folder(
            &authorized_browser_root()?,
            &from_path,
            &from,
            &to_path,
            &to,
        )
    })
    .await
    .map_err(|_| "跨目錄複製工作中斷")?;
    if result.is_ok() {
        telemetry::business_event("pet", "authorized_file_copy_to_folder", "copied");
    }
    result
}

#[tauri::command]
pub(crate) async fn move_authorized_file(
    from_path: Vec<String>,
    from: String,
    to_path: Vec<String>,
    to: String,
) -> Result<(), String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::move_file(
            &authorized_browser_root()?,
            &from_path,
            &from,
            &to_path,
            &to,
        )
    })
    .await
    .map_err(|_| "移動檔案工作中斷")?;
    if result.is_ok() {
        telemetry::business_event("pet", "authorized_file_move", "moved");
    }
    result
}

#[tauri::command]
pub(crate) async fn trash_authorized_file(
    path: Vec<String>,
    name: String,
) -> Result<String, String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::trash_file(
            &authorized_browser_root()?,
            &path,
            &name,
        )
    })
    .await
    .map_err(|_| "垃圾桶工作中斷")?;
    if result.is_ok() {
        telemetry::business_event("pet", "authorized_file_trash", "trashed");
    }
    result
}

#[tauri::command]
pub(crate) async fn preview_authorized_restore(
    receipt: String,
) -> Result<crate::fil::fil2001::api_dto::RestorePlan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::preview_restore(
            &authorized_browser_root()?,
            &receipt,
        )
    })
    .await
    .map_err(|_| "還原預覽工作中斷")?
}

#[tauri::command]
pub(crate) async fn confirm_authorized_restore(
    plan: crate::fil::fil2001::api_dto::RestorePlan,
) -> Result<crate::fil::fil2001::api_dto::RestoreResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::confirm_restore(
            &authorized_browser_root()?,
            &plan,
        )
    })
    .await
    .map_err(|_| "還原工作中斷，請重新核對檔案")?
}

#[tauri::command]
pub(crate) async fn compare_authorized_directory(
    path: Vec<String>,
) -> Result<crate::fil::fil2001::api_router::browser::DirectoryComparison, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::fil::fil2001::api_router::browser::compare(&authorized_browser_root()?, &path)
    })
    .await
    .map_err(|_| "目錄比對工作中斷")?
}

/// 由主控制台在背景讀取授權根掃描預覽。
#[tauri::command]
pub(crate) async fn scan_file_preview(
    window: tauri::WebviewWindow,
) -> Result<crate::fil::fil2001::api_router::organizer::ScanPreview, String> {
    if window.label() != "main" {
        return Err("請從控制台開啟掃描預覽".into());
    }
    tauri::async_runtime::spawn_blocking(|| {
        crate::fil::fil2001::api_router::organizer::scan_preview(&authorized_root()?)
            .map_err(|_| "無法掃描授權目錄".into())
    })
    .await
    .map_err(|_| "掃描預覽工作中斷")?
}

/// 由主控制台在背景讀取重複檔案預覽。
#[tauri::command]
pub(crate) async fn scan_duplicate_preview(
    window: tauri::WebviewWindow,
) -> Result<crate::fil::fil2001::api_router::organizer::DuplicatePreview, String> {
    use crate::fil::fil2001::api_router::organizer;
    if window.label() != "main" {
        return Err("請從控制台開啟重複檔案預覽".into());
    }
    tauri::async_runtime::spawn_blocking(|| {
        let scan = organizer::scan(&authorized_root()?).map_err(|_| "無法掃描授權目錄")?;
        Ok(organizer::duplicate_preview(&scan))
    })
    .await
    .map_err(|_| "重複檔案掃描工作中斷")?
}

#[tauri::command]
pub(crate) fn open_control_window(app: tauri::AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("控制視窗不存在")?;
    window.show().map_err(|_| "無法顯示控制視窗")?;
    window.set_focus().map_err(|_| "無法聚焦控制視窗".into())
}

#[tauri::command]
pub(crate) fn quit_pet(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub(crate) fn validate_new_pet_name(name: String) -> Result<String, String> {
    normalize_new_pet_name(&name)
}

#[tauri::command]
pub(crate) async fn delete_pet(
    id: String,
    expected_name: String,
    app: tauri::AppHandle,
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
) -> Result<(), String> {
    let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    let label = crate::pwb::pwb2001::api_router::windows::label(&id)?;
    if app.get_webview_window(&label).is_some() {
        return Err("請先在互動將寵物回籠，再刪除".into());
    }
    store.delete_closed_profile(&id, &expected_name).await?;
    app.state::<crate::pwb::pwb2001::api_service::runtime::Runtime>()
        .remove(&id);
    Ok(())
}

#[tauri::command]
pub(crate) async fn create_pet(
    name: String,
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
) -> Result<crate::pcm::pcm2001::api_router::store::SavedPet, String> {
    store.create(&name).await
}

#[tauri::command]
pub(crate) async fn pet_cage_status_by_id(
    id: String,
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
    app: tauri::AppHandle,
) -> Result<bool, String> {
    store.profile(&id).await?;
    Ok(app
        .get_webview_window(&crate::pwb::pwb2001::api_router::windows::label(&id)?)
        .is_none())
}

#[tauri::command]
pub(crate) async fn list_pets(
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
) -> Result<Vec<crate::pcm::pcm2001::api_router::store::SavedPet>, String> {
    store.list().await
}

#[tauri::command]
pub(crate) async fn active_pet(
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
    app: tauri::AppHandle,
) -> Result<Option<crate::pcm::pcm2001::api_router::store::SavedPet>, String> {
    for pet in store.list().await? {
        if app
            .get_webview_window(&crate::pwb::pwb2001::api_router::windows::label(&pet.id)?)
            .is_some()
        {
            return Ok(Some(pet));
        }
    }
    Ok(None)
}

#[tauri::command]
pub(crate) async fn rename_pet(
    id: String,
    name: String,
    app: tauri::AppHandle,
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
) -> Result<crate::pcm::pcm2001::api_router::store::SavedPet, String> {
    let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    let saved = store.rename(&id, &name).await?;
    // 只通知對應生活窗，避免更名事件誤切換控制窗選取。
    // 舊資料沒有可定位生活窗時，更名仍以 SQLite 提交為準。
    if let Ok(label) = crate::pwb::pwb2001::api_router::windows::label(&id) {
        if app.get_webview_window(&label).is_some() {
            app.emit_to(label, "pet-profile-changed", &saved)
                .map_err(|_| "已更名，但生活窗通知失敗".to_owned())?;
        }
    }
    Ok(saved)
}

#[tauri::command]
pub(crate) async fn select_pet(
    id: String,
    app: tauri::AppHandle,
    store: State<'_, crate::pcm::pcm2001::api_router::store::PetStore>,
) -> Result<crate::pcm::pcm2001::api_router::store::SavedPet, String> {
    let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    let saved = store.select_for_window(&id).await?;
    app.emit("pet-profile-changed", &saved)
        .map_err(|_| "選取已儲存，通知失敗，請重新載入生活窗".to_owned())?;
    Ok(saved)
}

#[derive(Default)]
pub(crate) struct StartupRestoreFailures(
    std::sync::Mutex<std::collections::HashMap<String, StartupRestoreFailure>>,
);

impl StartupRestoreFailures {
    fn record(&self, failure: StartupRestoreFailure) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|_| "啟動失敗紀錄無法使用".to_owned())?
            .insert(failure.id.clone(), failure);
        Ok(())
    }

    fn snapshot(&self) -> Result<Vec<StartupRestoreFailure>, String> {
        let mut rows: Vec<_> = self
            .0
            .lock()
            .map_err(|_| "啟動失敗紀錄無法使用".to_owned())?
            .values()
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(rows)
    }
}

/// 管理頁重開時可讀回先於 WebView 掛載發生的啟動錯誤。
#[tauri::command]
pub(crate) fn startup_restore_failures(
    reports: State<'_, StartupRestoreFailures>,
) -> Result<Vec<StartupRestoreFailure>, String> {
    reports.snapshot()
}

pub fn application(db: sqlx::SqlitePool) {
    tauri::Builder::default()
        .on_window_event(|window, event| {
            // 控制台關閉僅隱藏，讓既有 show/focus IPC 能恢復同一個 main。
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if let Err(error) = window.hide() {
                        // 隱藏失敗時仍保留視窗；不把錯誤當成銷毀成功。
                        eprintln!("隱藏控制視窗失敗：{error}");
                    }
                }
                return;
            }

            // 原生生活窗關閉與明確回籠指令使用相同交易。
            // 控制台視窗則維持關閉時隱藏的獨立行為。
            if let Some(id) =
                crate::pwb::pwb2001::api_router::windows::pet_id_from_window_label(window.label())
            {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let window = window.clone();
                        let store = window
                            .app_handle()
                            .state::<crate::pcm::pcm2001::api_router::store::PetStore>()
                            .inner()
                            .clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(error) =
                                crate::pwb::pwb2001::api_router::windows::cage_with_store(
                                    window.app_handle(),
                                    &store,
                                    &id,
                                )
                                .await
                            {
                                // 資料庫寫入失敗時保留生活窗，不能誤報已回籠。
                                eprintln!("生活窗直接關閉／回籠失敗：{error}");
                            }
                        });
                    }
                    _ => {}
                }
            }
        })
        .manage(Mutex::new(crate::common::domain::PetMachine::default()))
        .manage(crate::pwb::pwb2001::api_service::runtime::Runtime::default())
        .manage(StartupRestoreFailures::default())
        .manage(crate::scm::scm2001::api_service::scan_jobs::ScanJobs::default())
        .manage(crate::pcm::pcm2003::api_router::chat::AiState::new(
            Arc::new(MockChatModel),
        ))
        .manage(crate::pcm::pcm2001::api_router::store::PetStore { pool: db })
        .setup(|app| {
            let handle = app.handle().clone();
            let store = app
                .state::<crate::pcm::pcm2001::api_router::store::PetStore>()
                .inner()
                .clone();
            tauri::async_runtime::spawn(async move {
                let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
                match store.prepare_idle_startup().await {
                    Ok(pets) => {
                        let restore_store = store.clone();
                        let restore_handle = handle.clone();
                        let report_handle = handle.clone();
                        // 只抽離逐隻迴圈，保留每隻既有的活動快照／補償流程。
                        crate::pml::pml2001::api_service::implementation::restore_each(
                            pets,
                            move |pet| {
                                let store = restore_store.clone();
                                let handle = restore_handle.clone();
                                async move {
                                     crate::pml::pml2001::api_service::life_window::restore_life_window(
                                        &store,
                                        &pet.id,
                                        || crate::pwb::pwb2001::api_router::windows::open(&handle, &pet),
                                    )
                                    .await
                                }
                            },
                            move |pet, error| {
                                let failure = StartupRestoreFailure {
                                    id: pet.id.clone(),
                                    name: pet.name,
                                    reason: error,
                                };
                                // 先持久於此程序的查詢快照，再發事件以涵蓋 UI 尚未載入的情況。
                                if let Err(e) = report_handle
                                    .state::<StartupRestoreFailures>()
                                    .record(failure.clone())
                                {
                                    eprintln!("保存寵物 {} 啟動失敗紀錄異常：{e}", failure.id);
                                }
                                if let Err(e) = report_handle
                                    .emit("pet-startup-restore-failed", failure.clone())
                                {
                                    eprintln!("通知寵物 {} 啟動失敗異常：{e}", failure.id);
                                }
                                eprintln!("重啟恢復寵物 {} 失敗：{}", failure.id, failure.reason);
                            },
                        )
                        .await;
                    }
                    Err(error) => {
                        // DB 失敗時不可誤認沒有寵物，更不可將其標成回籠。
                        eprintln!("重啟讀取出籠寵物失敗：{error}");
                    }
                }
            });
            /* 原生選單事件不依賴前端回呼；即使選單由 JavaScript 建立，
             * Linux 仍由原生事件派送寵物命令。
             */
            app.on_menu_event(|app_handle, event| {
                // 生活窗原生選單必須帶入該隻寵物的 UUID。
                if let Some(id) = control_menu_pet_id(event.id().0.as_str()) {
                    let handle = app_handle.clone();
                    let store = app_handle
                        .state::<crate::pcm::pcm2001::api_router::store::PetStore>()
                        .inner()
                        .clone();
                    tauri::async_runtime::spawn(async move {
                        let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
                        match store.select_for_window(&id).await {
                            Ok(saved) => {
                                // 控制窗原有 Leptos 監聽此事件，選取成功才通知。
                                if let Err(error) = handle.emit("pet-profile-changed", &saved) {
                                    eprintln!("Day32 選取通知失敗：{error}");
                                    return;
                                }
                                if let Err(error) = open_control_window(handle) {
                                    eprintln!("Day32 無法開啟控制窗：{error}");
                                }
                            }
                            Err(error) => eprintln!("Day32 選取寵物失敗：{error}"),
                        }
                    });
                    return;
                }

                if event.id().0.as_str() == "open_control" {
                    let _ = open_control_window(app_handle.clone());
                    return;
                }

                if let Some(scoped) = event.id().0.strip_prefix("pet:") {
                    if let Some((id, action)) = scoped.split_once(':') {
                        if matches!(action, "walk" | "sit" | "cage") {
                            let handle = app_handle.clone();
                            let id = id.to_owned();
                            let action = action.to_owned();
                            let store = handle
                                .state::<crate::pcm::pcm2001::api_router::store::PetStore>()
                                .inner()
                                .clone();
                            tauri::async_runtime::spawn(async move {
                                let result = if action == "cage" {
                                    crate::pwb::pwb2001::api_router::windows::cage_with_store(
                                        &handle, &store, &id,
                                    )
                                    .await
                                } else {
                                    crate::pml::pml2001::api_service::life_window::change_walk_choice(
                                        &store,
                                        &id,
                                        action == "walk",
                                        &roam::Desktop(handle),
                                    )
                                    .await
                                    .map(|_| ())
                                };
                                if let Err(error) = result {
                                    eprintln!("寵物活動操作失敗：{error}");
                                }
                            });
                            return;
                        }
                        let command = match action {
                            "sleep" => Some(crate::common::domain::PetCommand::Sleep),
                            "wake" => Some(crate::common::domain::PetCommand::Wake),
                            "interact" => Some(crate::common::domain::PetCommand::Interact),
                            _ => None,
                        };
                        if let Some(command) = command {
                            let _ = crate::pwb::pwb2001::api_router::windows::dispatch_and_emit(
                                app_handle, id, command,
                            );
                        }
                    }
                    return;
                }

                let command = match event.id().0.as_str() {
                    "interact" => Some(crate::common::domain::PetCommand::Interact),
                    "sleep" => Some(crate::common::domain::PetCommand::Sleep),
                    "wake" => Some(crate::common::domain::PetCommand::Wake),
                    _ => None,
                };

                let Some(command) = command else {
                    return;
                };

                let pet = app_handle.state::<Mutex<PetMachine>>();

                if let Err(error) = dispatch_pet_command(app_handle, pet.inner(), command) {
                    eprintln!("pet context menu command failed: {error}");
                }
            });
            Ok(())
        })
        .invoke_handler({
            let normal: Box<dyn Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync> =
                Box::new(tauri::generate_handler![
                    crate::pcm::pcm2002::api_router::settings::load_pet_settings,
                    crate::pcm::pcm2002::api_router::appearance::load_idle_settings,
                    crate::pcm::pcm2002::api_router::appearance::preview_idle_appearance,
                    crate::pcm::pcm2002::api_router::appearance::save_idle_appearance,
                    crate::pcm::pcm2002::api_router::appearance::get_idle_appearance,
                    crate::pcm::pcm2002::api_router::settings::save_pet_settings,
                    crate::pcm::pcm2002::api_router::settings::save_pet_settings_checked,
                    crate::pcm::pcm2002::api_router::settings::resync_pet_settings,
                    get_pet_state,
                    send_pet_command,
                    chat_with_pet,
                    crate::pml::pml2001::api_router::implementation::pet_idle_status,
                    crate::pml::pml2001::api_router::implementation::set_pet_idle_choice,
                    browse_authorized_directory,
                    preview_authorized_text,
                    create_authorized_directory,
                    rename_authorized_entry,
                    copy_authorized_file,
                    copy_authorized_file_to_folder,
                    move_authorized_file,
                    trash_authorized_file,
                    preview_authorized_restore,
                    confirm_authorized_restore,
                    compare_authorized_directory,
                    scan_file_preview,
                    run_cancellable_file_scan,
                    cancel_file_scan,
                    scan_duplicate_preview,
                    open_control_window,
                    quit_pet,
                    validate_new_pet_name,
                    create_pet,
                    delete_pet,
                    rename_pet,
                    list_pets,
                    startup_restore_failures,
                    pet_cage_status_by_id,
                    active_pet,
                    select_pet,
                    crate::pml::pml2001::api_router::implementation::pet_activity_status,
                    crate::pml::pml2001::api_router::implementation::set_pet_walk,
                    crate::pwb::pwb2001::api_router::windows::set_pet_default_caged,
                    crate::pwb::pwb2001::api_router::windows::saved_pet_profile,
                    crate::pwb::pwb2001::api_router::windows::open_saved_pet,
                    crate::pwb::pwb2001::api_router::windows::present_pet_life_window,
                    crate::pwb::pwb2001::api_router::windows::report_pet_life_window_failure,
                    crate::pwb::pwb2001::api_router::windows::recover_pet_life_window,
                    crate::pwb::pwb2001::api_router::windows::get_saved_pet_state,
                    crate::pwb::pwb2001::api_router::windows::send_saved_pet_command,
                    crate::pwb::pwb2001::api_router::windows::cage_saved_pet,
                    crate::pwb::pwb2001::api_router::windows::find_saved_pet,
                ]);
            move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
                #[cfg(feature = "e2e-tests")]
                if invoke.message.command() == "advance_pet_idle_clock" {
                    let advance: Box<dyn Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync> =
                        Box::new(tauri::generate_handler![
                            crate::pml::pml2001::api_router::implementation::advance_pet_idle_clock
                        ]);
                    return advance(invoke);
                }
                normal(invoke)
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to run Rust AI Desktop Pet");
}

#[cfg(test)]
mod roam_setting_tests {
    use crate::pml::pml2001::api_service::implementation::roam::roam_enabled_value;

    #[test]
    fn roam_requires_explicit_opt_in() {
        assert!(!roam_enabled_value(None));
        assert!(!roam_enabled_value(Some("")));
        assert!(!roam_enabled_value(Some("false")));
        assert!(!roam_enabled_value(Some("TRUE")));
        assert!(roam_enabled_value(Some("true")));
        assert!(roam_enabled_value(Some("1")));
    }
}

#[cfg(test)]
mod pet_creation_tests {
    use crate::pcm::common::name::normalize_new_pet_name;

    #[test]
    fn accepts_trimmed_chinese_name() {
        assert_eq!(normalize_new_pet_name("  小橘  "), Ok("小橘".into()));
    }
    #[test]
    fn rejects_blank_and_long_names() {
        assert!(normalize_new_pet_name("  ").is_err());
        assert!(normalize_new_pet_name(&"寵".repeat(33)).is_err());
    }
}

#[cfg(test)]
mod capability_tests {
    #[test]
    fn dynamic_pet_windows_can_listen_without_global_window_wildcard() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../../capabilities/default.json")).unwrap();
        let windows = capability["windows"].as_array().unwrap();
        assert!(windows.iter().any(|v| v.as_str() == Some("main")));
        assert!(windows.iter().any(|v| v.as_str() == Some("pet-*")));
        assert!(!windows.iter().any(|v| v.as_str() == Some("*")));
        let permissions = capability["permissions"].as_array().unwrap();
        assert!(
            permissions
                .iter()
                .any(|v| v.as_str() == Some("core:event:default"))
        );
    }
}

#[cfg(test)]
mod control_selection_tests {
    use crate::scm::scm2001::api_service::menu_scope::control_menu_pet_id;

    #[test]
    fn open_control_menu_is_scoped_to_one_valid_pet() {
        let id = "123e4567-e89b-42d3-a456-426614174000";
        assert_eq!(
            control_menu_pet_id(&format!("pet:{id}:open_control")),
            Some(id.to_string())
        );
        for invalid in [
            "open_control",
            "pet:other:open_control",
            "pet:123e4567-e89b-42d3-a456-426614174000:sleep",
            "pet:123e4567-e89b-42d3-a456-426614174000:open_control:extra",
        ] {
            assert_eq!(control_menu_pet_id(invalid), None);
        }
    }
}

#[cfg(test)]
mod restore_reports_tests {
    use crate::config::native::*;
    use std::sync::Arc;
    use std::sync::Mutex;

    fn failure(
        id: &str,
        reason: &str,
    ) -> crate::pml::pml2001::api_service::implementation::StartupRestoreFailure {
        crate::pml::pml2001::api_service::implementation::StartupRestoreFailure {
            id: id.to_owned(),
            name: format!("寵物{id}"),
            reason: reason.to_owned(),
        }
    }

    #[test]
    fn report_snapshot_is_per_uuid_sorted_and_same_uuid_replaces_older_error() {
        let reports = StartupRestoreFailures::default();
        reports.record(failure("b", "開窗失敗")).unwrap();
        reports.record(failure("a", "讀取失敗")).unwrap();
        reports.record(failure("b", "補償失敗")).unwrap();
        let rows = reports.snapshot().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "a");
        assert_eq!(rows[1].id, "b");
        assert_eq!(rows[1].reason, "補償失敗");
    }

    #[tokio::test]
    async fn failed_uuid_is_reported_and_next_uuid_is_still_attempted() {
        let reports = Arc::new(StartupRestoreFailures::default());
        let attempts = Arc::new(Mutex::new(Vec::<String>::new()));
        let for_attempt = attempts.clone();
        let for_report = reports.clone();
        crate::pml::pml2001::api_service::implementation::restore_each(
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            move |id| {
                let attempts = for_attempt.clone();
                async move {
                    attempts.lock().unwrap().push(id.clone());
                    if id == "b" {
                        Err("原生視窗失敗，活動已回滾".into())
                    } else {
                        Ok(())
                    }
                }
            },
            move |id, reason| {
                for_report.record(failure(&id, &reason)).unwrap();
            },
        )
        .await;
        assert_eq!(*attempts.lock().unwrap(), vec!["a", "b", "c"]);
        let rows = reports.snapshot().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "b");
        assert!(rows[0].reason.contains("已回滾"));
    }
}

pub(crate) mod roam {
    use crate::common::domain::PetState;
    use crate::pml::pml2001::api_service::implementation::roam::{self, RoamDesktop, RoamWindow};
    use crate::pwb::pwb2001::api_router::windows;
    use tauri::Manager;
    use tauri::PhysicalPosition;

    use crate::pml::pml2001::api_service::implementation::idle_sessions::{self, IdleWindow};
    use tauri::Emitter;

    pub(crate) struct Desktop(pub(crate) tauri::AppHandle);

    impl IdleWindow for Desktop {
        fn is_open(&self, id: &str) -> Result<bool, String> {
            Ok(self.0.get_webview_window(&windows::label(id)?).is_some())
        }

        fn state(&self, id: &str) -> Result<PetState, String> {
            self.0
                .state::<crate::pwb::pwb2001::api_service::runtime::Runtime>()
                .snapshot(id)
                .map(|s| s.state)
        }

        fn dispatch(
            &self,
            id: &str,
            command: crate::common::domain::PetCommand,
        ) -> Result<(), String> {
            windows::dispatch_and_emit(&self.0, id, command).map(|_| ())
        }

        fn publish(&self, status: crate::pml::pml2001::api_dto::implementation::IdleStatus) {
            let _ = self.0.emit("pet-idle-changed", status);
        }
    }

    pub(crate) fn start_idle(app: tauri::AppHandle, id: &str) {
        let desktop = Desktop(app);
        let Some(token) = idle_sessions::start(id, &desktop) else {
            return;
        };
        let store = desktop
            .0
            .state::<crate::pcm::pcm2001::api_router::store::PetStore>()
            .inner()
            .clone();
        let id = id.to_owned();
        tauri::async_runtime::spawn(async move {
            idle_sessions::run(&store, &desktop, &id, token).await;
        });
    }

    impl RoamDesktop for Desktop {
        type Window = tauri::WebviewWindow;

        fn window(&self, label: &str) -> Option<Self::Window> {
            self.0.get_webview_window(label)
        }

        fn state(&self, id: &str) -> Option<PetState> {
            self.0
                .state::<crate::pwb::pwb2001::api_service::runtime::Runtime>()
                .snapshot(id)
                .ok()
                .map(|s| s.state)
        }
    }

    impl RoamWindow for tauri::WebviewWindow {
        fn position(&self) -> Result<roam::Position, String> {
            let position = self.outer_position().map_err(|e| e.to_string())?;
            Ok(roam::Position {
                x: position.x,
                y: position.y,
            })
        }

        fn size(&self) -> Result<roam::Size, String> {
            let size = self.outer_size().map_err(|e| e.to_string())?;
            Ok(roam::Size {
                width: size.width,
                height: size.height,
            })
        }

        fn work_area(&self) -> Result<roam::WorkArea, String> {
            let monitor = self
                .current_monitor()
                .map_err(|e| e.to_string())?
                .ok_or("找不到寵物所在螢幕")?;
            let area = monitor.work_area();
            Ok(roam::WorkArea {
                position: roam::Position {
                    x: area.position.x,
                    y: area.position.y,
                },
                size: roam::Size {
                    width: area.size.width,
                    height: area.size.height,
                },
            })
        }

        fn move_to(&self, requested: roam::Position) -> Result<(), String> {
            self.set_position(PhysicalPosition {
                x: requested.x,
                y: requested.y,
            })
            .map_err(|e| e.to_string())
        }
    }

    pub(crate) fn spawn_for_pet(app: tauri::AppHandle, label: String) {
        let Some(id) = windows::pet_id_from_window_label(&label) else {
            return;
        };
        let Some(active) = roam::register_task(&label) else {
            return;
        };
        let store = app
            .state::<crate::pcm::pcm2001::api_router::store::PetStore>()
            .inner()
            .clone();
        tauri::async_runtime::spawn(async move {
            roam::run(&store, &Desktop(app), &id, &label, active).await;
        });
    }
}

#[tauri::command]
pub(crate) async fn run_cancellable_file_scan(
    window: tauri::WebviewWindow,
    jobs: tauri::State<'_, crate::scm::scm2001::api_service::scan_jobs::ScanJobs>,
    request_id: String,
) -> Result<Option<crate::fil::fil2001::api_router::organizer::ScanPreview>, String> {
    if window.label() != "main"
        || request_id.is_empty()
        || request_id.len() > 20
        || !request_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("無法辨識一般掃描要求".into());
    }
    let job = jobs.start(request_id)?;
    tauri::async_runtime::spawn_blocking(move || job.run(&NativeFileScan))
        .await
        .map_err(|_| "掃描工作中斷")?
}

struct NativeFileScan;

impl crate::scm::scm2001::api_service::scan_jobs::ScanPort for NativeFileScan {
    type Preview = crate::fil::fil2001::api_router::organizer::ScanPreview;

    fn scan(
        &self,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self::Preview, crate::scm::scm2001::api_service::scan_jobs::ScanFailure> {
        use crate::fil::fil2001::api_router::organizer::{self, FileOrganizerError};
        use crate::scm::scm2001::api_service::scan_jobs::ScanFailure;
        let root = authorized_root().map_err(ScanFailure::Failed)?;
        organizer::scan_preview_cancellable(&root, cancelled).map_err(|error| match error {
            FileOrganizerError::Cancelled => ScanFailure::Cancelled,
            _ => ScanFailure::Failed("無法掃描授權目錄".into()),
        })
    }
}

#[tauri::command]
pub(crate) fn cancel_file_scan(
    window: tauri::WebviewWindow,
    jobs: tauri::State<'_, crate::scm::scm2001::api_service::scan_jobs::ScanJobs>,
    request_id: String,
) -> Result<bool, String> {
    if window.label() != "main" {
        return Err("請從控制台取消掃描".into());
    }
    Ok(jobs.cancel(&request_id))
}
