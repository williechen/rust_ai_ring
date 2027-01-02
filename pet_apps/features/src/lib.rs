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
    let normal: Box<dyn Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync> =
        Box::new(tauri::generate_handler![
            crate::pcm::pcm2002::api_router::appearance::load_idle_settings,
            crate::pcm::pcm2002::api_router::appearance::preview_idle_appearance,
            crate::pcm::pcm2002::api_router::appearance::save_idle_appearance,
            crate::pcm::pcm2002::api_router::appearance::get_idle_appearance,
            crate::pcm::pcm2002::api_router::settings::save_pet_settings_checked,
            crate::pcm::pcm2002::api_router::settings::resync_pet_settings,
            crate::pml::pml2001::api_router::implementation::pet_idle_status,
            crate::pml::pml2001::api_router::implementation::set_pet_idle_choice,
            crate::pcm::pcm2003::api_router::chat::chat_with_pet,
            crate::fil::fil2001::api_router::commands::browse_authorized_directory,
            crate::fil::fil2001::api_router::commands::preview_authorized_text,
            crate::fil::fil2001::api_router::commands::create_authorized_directory,
            crate::fil::fil2001::api_router::commands::rename_authorized_entry,
            crate::fil::fil2001::api_router::commands::copy_authorized_file,
            crate::fil::fil2001::api_router::commands::copy_authorized_file_to_folder,
            crate::fil::fil2001::api_router::commands::move_authorized_file,
            crate::fil::fil2001::api_router::commands::trash_authorized_file,
            crate::fil::fil2001::api_router::commands::preview_authorized_restore,
            crate::fil::fil2001::api_router::commands::confirm_authorized_restore,
            crate::fil::fil2001::api_router::commands::compare_authorized_directory,
            crate::scm::scm2001::api_router::scan::run_cancellable_duplicate_scan,
            crate::scm::scm2001::api_router::scan::run_cancellable_file_scan,
            crate::scm::scm2001::api_router::scan::cancel_file_scan,
            crate::scm::scm2001::api_router::control_window::open_control_window,
            crate::scm::scm2001::api_router::control_window::quit_pet,
            crate::pcm::pcm2001::api_router::commands::create_pet,
            crate::pcm::pcm2001::api_router::commands::delete_pet,
            crate::pcm::pcm2001::api_router::commands::list_pets,
            crate::pml::pml2001::api_router::restore_reports::startup_restore_failures,
            crate::pcm::pcm2001::api_router::commands::active_pet,
            crate::pcm::pcm2001::api_router::commands::select_pet,
            crate::pml::pml2001::api_router::implementation::pet_activity_status,
            crate::pml::pml2001::api_router::implementation::set_pet_walk,
            crate::pml::pml2001::api_router::implementation::set_pet_default_caged,
            crate::pcm::pcm2001::api_router::commands::saved_pet_profile,
            crate::pml::pml2001::api_router::implementation::open_saved_pet,
            crate::pwb::pwb2001::api_router::windows::present_pet_life_window,
            crate::pwb::pwb2001::api_router::windows::report_pet_life_window_failure,
            crate::pml::pml2001::api_router::implementation::recover_pet_life_window,
            crate::pwb::pwb2001::api_router::windows::get_saved_pet_state,
            crate::pml::pml2001::api_router::implementation::cage_saved_pet,
            crate::pml::pml2001::api_router::implementation::find_saved_pet,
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
