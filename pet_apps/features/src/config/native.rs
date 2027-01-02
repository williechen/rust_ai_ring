use ai_core::MockChatModel;

use std::sync::Arc;
use tauri::Emitter;
use tauri::Manager;

use crate::fil::fil2001::api_router::scan::{AuthorizedDuplicateScan, AuthorizedFileScan};
use crate::pcm::pcm2001::api_router::commands::DeletedPetCleanup;
use crate::pcm::pcm2003::api_router::chat::AiState;
use crate::pml::pml2001::api_router::restore_reports::StartupRestoreFailures;
use crate::pml::pml2001::api_service::life_window::LifeDesktops;
use crate::sam::sam2001::api_router::open_control_window;
use crate::sam::sam2001::api_service::control_menu_pet_id;
use crate::scm::scm2001::api_router::scan::ScanSources;

pub fn application(db: sqlx::SqlitePool) {
    #[cfg(target_os = "linux")]
    super::realtime::guard_cpu_limit();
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
            if let Some(id) = crate::common::window_label::pet_id_from_window_label(window.label())
            {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let window = window.clone();
                        let store = window
                            .app_handle()
                            .state::<crate::pml::pml2001::sql_service::store::ActivityStore>()
                            .inner()
                            .clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(error) =
                                roam::cage(window.app_handle(), &store, &id)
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
        .manage(crate::pwb::pwb2001::api_service::runtime::Runtime::new(
            crate::pml::pml2001::api_service::life_window::stop_tasks,
        ))
        .manage(StartupRestoreFailures::default())
        .manage(crate::scm::scm2001::api_service::scan_jobs::ScanJobs::default())
        .manage(ScanSources {
            files: Arc::new(AuthorizedFileScan),
            duplicates: Arc::new(AuthorizedDuplicateScan),
        })
        .manage(AiState {
            model: Arc::new(MockChatModel),
            profiles: crate::config::stores::pet_profiles(db.clone()),
            replied: |app, id| {
                crate::pml::pml2001::api_service::implementation::idle_sessions::response(
                    &roam::Desktop(app),
                    id,
                )
            },
        })
        .manage(LifeDesktops(|app| Box::new(roam::Desktop(app))))
        .manage(DeletedPetCleanup(|app, id| {
            app.state::<crate::pwb::pwb2001::api_service::runtime::Runtime>()
                .remove(id)
        }))
        .manage(crate::common::window_label::OpenWindowLookup(|app, id| {
            app.state::<crate::pwb::pwb2001::api_service::runtime::Runtime>()
                .instance(id)
        }))
        .manage(crate::config::stores::pet_store(db.clone()))
        .manage(crate::config::stores::activity_store(db.clone()))
        .manage(db)
        .setup(|app| {
            tauri::async_runtime::spawn(
                crate::pml::pml2001::api_router::restore_reports::restore_on_startup(
                    app.handle().clone(),
                ),
            );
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
                        let _operation = crate::common::lifecycle::lifecycle_guard().await;
                        match store.select(&id).await {
                            Ok(saved) => {
                                // 控制窗原有 Leptos 監聽此事件，選取成功才通知。
                                if let Err(error) = handle.emit("pet-profile-changed", &saved) {
                                    eprintln!("選取通知失敗：{error}");
                                    return;
                                }
                                if let Err(error) = open_control_window(handle) {
                                     eprintln!("無法開啟控制窗：{error}");
                                }
                            }
                             Err(error) => eprintln!("選取寵物失敗：{error}"),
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
                                .state::<crate::pml::pml2001::sql_service::store::ActivityStore>()
                                .inner()
                                .clone();
                            tauri::async_runtime::spawn(async move {
                                let result = if action == "cage" {
                                    roam::cage(&handle, &store, &id)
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
            });
            Ok(())
        })
        .invoke_handler(crate::invoke_handler())
        .run(tauri::generate_context!())
        .expect("failed to run Rust AI Desktop Pet");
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

pub(crate) mod roam {
    use crate::common::domain::PetState;
    use crate::pml::pml2001::api_service::implementation::roam::{self, RoamDesktop, RoamWindow};
    use crate::pml::pml2001::api_service::life_window::LifeDesktop;
    use crate::pwb::pwb2001::api_router::windows;
    use tauri::Manager;
    use tauri::PhysicalPosition;

    use crate::pml::pml2001::api_service::implementation::idle_sessions::{self, IdleWindow};
    use tauri::Emitter;

    pub(crate) struct Desktop(pub(crate) tauri::AppHandle);

    /// 將 PML2001 生活窗用例接到 PWB2001 原生視窗與背景活動。
    impl LifeDesktop for Desktop {
        /// 僅真正建立新生活窗後啟動背景活動；既有視窗只聚焦。
        fn open(&self, pet: &crate::common::pet::SavedPet) -> Result<(), String> {
            if windows::open(&self.0, pet)? {
                let label = crate::common::window_label::life_window_label(&pet.id)?;
                start_idle(self.0.clone(), &pet.id);
                spawn_for_pet(self.0.clone(), label);
            }
            Ok(())
        }

        fn close(&self, id: &str) -> Result<(), String> {
            windows::close_window(&self.0, id)
        }

        /// 找回期間暫停散步，完成後無論成敗都重新開始。
        fn focus(&self, id: &str) -> Result<(), String> {
            let window = windows::visible_life_window(&self.0, id)?;
            roam::stop_for_pet(window.label());
            let result = windows::recover_life_window(&window);
            spawn_for_pet(self.0.clone(), window.label().to_owned());
            result
        }

        fn require_recovery(&self, id: &str, instance: uuid::Uuid) -> Result<(), String> {
            self.0
                .state::<crate::pwb::pwb2001::api_service::runtime::Runtime>()
                .require_recovery(id, instance)
        }
    }

    /// 原生關窗與選單回籠共用的生活窗關閉流程。
    pub(crate) async fn cage(
        app: &tauri::AppHandle,
        store: &crate::pml::pml2001::sql_service::store::ActivityStore,
        id: &str,
    ) -> Result<(), String> {
        crate::pml::pml2001::api_service::life_window::close_life_window(store, id, || {
            Desktop(app.clone()).close(id)
        })
        .await
    }

    impl IdleWindow for Desktop {
        fn is_open(&self, id: &str) -> Result<bool, String> {
            Ok(self
                .0
                .get_webview_window(&crate::common::window_label::life_window_label(id)?)
                .is_some())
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
            .state::<crate::pml::pml2001::sql_service::store::ActivityStore>()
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
        let Some(id) = crate::common::window_label::pet_id_from_window_label(&label) else {
            return;
        };
        let Some(active) = roam::register_task(&label) else {
            return;
        };
        let store = app
            .state::<crate::pml::pml2001::sql_service::store::ActivityStore>()
            .inner()
            .clone();
        tauri::async_runtime::spawn(async move {
            roam::run(&store, &Desktop(app), &id, &label, active).await;
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::atomic::Ordering;

        #[test]
        fn runtime_cleanup_cancels_only_the_removed_pet() {
            let a = uuid::Uuid::new_v4().to_string();
            let b = uuid::Uuid::new_v4().to_string();
            let la = crate::common::window_label::life_window_label(&a).unwrap();
            let lb = crate::common::window_label::life_window_label(&b).unwrap();
            let aa = roam::register_task(&la).unwrap();
            let bb = roam::register_task(&lb).unwrap();
            let runtime = crate::pwb::pwb2001::api_service::runtime::Runtime::new(
                crate::pml::pml2001::api_service::life_window::stop_tasks,
            );
            runtime.remove(&a);
            assert!(!aa.load(Ordering::Acquire));
            assert!(bb.load(Ordering::Acquire));
            roam::stop_for_pet(&lb);
        }
    }
}
