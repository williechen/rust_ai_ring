use crate::pcm::pcm2001::api_router::store::PetStore;
use crate::pcm::pcm2001::api_router::store::SavedPet;
use crate::pcm::pcm2001::api_service::profile::PetProfile;
use crate::pcm::pcm2002::api_service::implementation::ProfileNotification;
use crate::pcm::pcm2002::api_service::implementation::SettingsSaved;
use tauri::Emitter;
use tauri::Manager;
use tauri::State;

pub(super) struct WindowNotification<'a>(pub(super) &'a tauri::AppHandle);
impl ProfileNotification for WindowNotification<'_> {
    fn notify(&self, id: &str, p: &PetProfile) -> Result<(), String> {
        let label = crate::pwb::pwb2001::api_router::windows::label(id)?;
        if let Some(window) = self.0.get_webview_window(&label) {
            window
                .set_title(&p.name)
                .map_err(|_| "生活窗標題更新失敗")?;
            self.0
                .emit_to(
                    label,
                    "pet-profile-changed",
                    SavedPet {
                        id: id.into(),
                        name: p.name.clone(),
                        species: p.species.clone(),
                    },
                )
                .map_err(|_| "生活窗設定通知失敗")?;
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn load_pet_settings(
    id: String,
    store: State<'_, PetStore>,
) -> Result<PetProfile, String> {
    crate::pcm::pcm2002::api_service::implementation::load(
        &crate::pcm::pcm2002::sql_service::settings::SqlitePetSettings(store.pool.clone()),
        &id,
    )
    .await
}

#[tauri::command]
pub async fn save_pet_settings(
    id: String,
    profile: PetProfile,
    store: State<'_, PetStore>,
    app: tauri::AppHandle,
) -> Result<SettingsSaved, String> {
    crate::pwb::pwb2001::api_router::windows::label(&id)?;
    let _guard = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    crate::pcm::pcm2002::api_service::implementation::save_and_notify(
        &crate::pcm::pcm2002::sql_service::settings::SqlitePetSettings(store.pool.clone()),
        &WindowNotification(&app),
        &id,
        profile,
    )
    .await
}

#[tauri::command]
pub async fn resync_pet_settings(
    id: String,
    store: State<'_, PetStore>,
    app: tauri::AppHandle,
) -> Result<SettingsSaved, String> {
    crate::pwb::pwb2001::api_router::windows::label(&id)?;
    let _guard = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    crate::pcm::pcm2002::api_service::implementation::resynchronize(
        &crate::pcm::pcm2002::sql_service::settings::SqlitePetSettings(store.pool.clone()),
        &WindowNotification(&app),
        &id,
    )
    .await
}

#[tauri::command]
pub async fn save_pet_settings_checked(
    id: String,
    profile: PetProfile,
    expected: PetProfile,
    store: State<'_, PetStore>,
    app: tauri::AppHandle,
) -> Result<SettingsSaved, String> {
    crate::pwb::pwb2001::api_router::windows::label(&id)?;
    let _guard = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    crate::pcm::pcm2002::api_service::implementation::save_checked_and_notify(
        &crate::pcm::pcm2002::sql_service::settings::SqlitePetSettings(store.pool.clone()),
        &WindowNotification(&app),
        &id,
        profile,
        expected,
    )
    .await
}
