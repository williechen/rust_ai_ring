use super::super::api_dto::appearance::{ChangeIdle, IdleSaved, IdleSettings};
use super::super::api_service::appearance::{hash, png_uri, read_png, validated_png};
use super::super::api_service::implementation::{ProfileNotification, normalize};
use super::super::sql_mapper::IdleAppearanceStore;
use super::super::sql_service::appearance::SqliteIdleAppearance;
use crate::pcm::pcm2001::api_router::store::PetStore;
use crate::pwb::pwb2001::api_router::windows::pet_id_from_window_label;
use crate::pwb::pwb2001::api_service::runtime::Runtime;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use uuid::Uuid;
mod files;

fn main_only(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("僅控制台可修改待機外觀".into())
    }
}
fn canonical_uuid(raw: &str) -> Result<Uuid, String> {
    Uuid::parse_str(raw)
        .ok()
        .filter(|id| id.to_string() == raw)
        .ok_or_else(|| "識別格式無效".into())
}
#[tauri::command]
pub async fn load_idle_settings(
    window: WebviewWindow,
    id: String,
    store: State<'_, PetStore>,
) -> Result<IdleSettings, String> {
    main_only(&window)?;
    canonical_uuid(&id)?;
    SqliteIdleAppearance(store.pool.clone()).settings(&id).await
}
#[tauri::command]
pub async fn preview_idle_appearance(
    window: WebviewWindow,
    id: String,
    candidate: String,
    store: State<'_, PetStore>,
) -> Result<String, String> {
    main_only(&window)?;
    canonical_uuid(&id)?;
    let _guard = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    let current = SqliteIdleAppearance(store.pool.clone())
        .settings(&id)
        .await?;
    if !current.available {
        return Err("此平台尚未啟用待機換圖".into());
    }
    let image = tokio::task::spawn_blocking(move || validated_png(&candidate))
        .await
        .map_err(|_| "圖片處理中斷")??;
    Ok(png_uri(&image.bytes))
}
#[tauri::command]
pub async fn save_idle_appearance(
    window: WebviewWindow,
    app: AppHandle,
    store: State<'_, PetStore>,
    mut change: ChangeIdle,
) -> Result<IdleSaved, String> {
    main_only(&window)?;
    let pet = canonical_uuid(&change.id)?;
    let operation = canonical_uuid(&change.operation_id)?;
    if !cfg!(target_os = "linux") {
        return Err("此平台尚未啟用待機換圖".into());
    }
    change.profile = normalize(change.profile)?;
    // 以既有生命週期鎖序列化受限解碼、落檔與視窗讀回。
    let _guard = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    let candidate = std::mem::take(&mut change.candidate);
    let image = tokio::task::spawn_blocking(move || validated_png(&candidate))
        .await
        .map_err(|_| "圖片處理中斷")??;
    let fingerprint = serde_json::to_vec(&(
        &change.id,
        &change.expected,
        &change.profile,
        change.revision,
        hash(&image.bytes),
    ))
    .map_err(|_| "無法記錄外觀操作")?;
    let root = app
        .path()
        .app_data_dir()
        .map_err(|_| "找不到外觀儲存目錄")?;
    let settings = SqliteIdleAppearance(store.pool.clone())
        .commit(&change, &hash(&fingerprint), &image, || {
            files::place(&root, pet, operation, &image.bytes)
        })
        .await?;
    let sync_warning = super::settings::WindowNotification(&app)
        .notify(&change.id, &settings.profile)
        .err();
    Ok(IdleSaved {
        settings,
        sync_warning,
    })
}
#[tauri::command]
pub async fn get_idle_appearance(
    window: WebviewWindow,
    app: AppHandle,
    store: State<'_, PetStore>,
    instance: Uuid,
) -> Result<Option<String>, String> {
    let id = pet_id_from_window_label(window.label()).ok_or("只允許生活窗讀取自身外觀")?;
    let _guard = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
    let runtime = app.state::<Runtime>();
    if runtime.instance(&id) != Some(instance) {
        return Err("生活窗已變更".into());
    }
    let result = match SqliteIdleAppearance(store.pool.clone())
        .current(&id)
        .await?
    {
        None => None,
        Some(asset) => {
            let root = app
                .path()
                .app_data_dir()
                .map_err(|_| "找不到外觀儲存目錄")?;
            let file = files::open(
                &root,
                canonical_uuid(&id)?,
                canonical_uuid(&asset.asset_id)?,
            )?;
            Some(read_png(file, &asset.sha256, asset.size_bytes)?)
        }
    };
    if runtime.instance(&id) != Some(instance) {
        return Err("生活窗已變更".into());
    }
    Ok(result)
}
