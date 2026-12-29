#![recursion_limit = "512"]
pub mod common;
pub mod config;
pub mod fil;
pub mod pcm;
pub mod pml;
pub mod pwb;
pub mod scm;

/// 在產品入口統一註冊 Pet Native IPC 命令；各功能保留自身 handler。
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn invoke_handler()
-> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    use crate::config::native::*;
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
            run_cancellable_duplicate_scan,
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
}
