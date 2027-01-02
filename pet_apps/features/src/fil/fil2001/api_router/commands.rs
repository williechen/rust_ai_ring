//! FIL2001 授權目錄檔案操作的原生入口。
use crate::fil::fil2001::api_dto::{RestorePlan, RestoreResult};
use crate::fil::fil2001::api_router::browser;
use crate::fil::fil2001::api_router::organizer::AuthorizedRoot;
use crate::fil::fil2001::api_service::text_preview;

/// 檔案操作只接受不含符號連結的授權根目錄。
fn authorized_browser_root() -> Result<AuthorizedRoot, String> {
    let configured = std::env::var_os("PET_AUTHORIZED_ROOT").ok_or("尚未設定授權目錄")?;
    let absolute = std::path::absolute(configured).map_err(|_| "授權目錄無效")?;
    let root = AuthorizedRoot::new(&absolute).map_err(|_| "授權目錄無法使用")?;
    if root.path() != absolute {
        return Err("授權目錄不可使用符號連結".into());
    }
    Ok(root)
}

#[tauri::command]
pub(crate) async fn browse_authorized_directory(
    path: Vec<String>,
) -> Result<browser::DirectoryListing, String> {
    tauri::async_runtime::spawn_blocking(move || {
        browser::browse(&authorized_browser_root()?, &path)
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
        text_preview::read(&authorized_browser_root()?, &path, &name)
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
        browser::create_directory(&authorized_browser_root()?, &path, &name)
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
        browser::rename_entry(&authorized_browser_root()?, &path, &from, &to)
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
        browser::copy_file(&authorized_browser_root()?, &path, &from, &to)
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
        browser::copy_file_to_folder(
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
        browser::move_file(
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
        browser::trash_file(&authorized_browser_root()?, &path, &name)
    })
    .await
    .map_err(|_| "垃圾桶工作中斷")?;
    if result.is_ok() {
        telemetry::business_event("pet", "authorized_file_trash", "trashed");
    }
    result
}

#[tauri::command]
pub(crate) async fn preview_authorized_restore(receipt: String) -> Result<RestorePlan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        browser::preview_restore(&authorized_browser_root()?, &receipt)
    })
    .await
    .map_err(|_| "還原預覽工作中斷")?
}

#[tauri::command]
pub(crate) async fn confirm_authorized_restore(plan: RestorePlan) -> Result<RestoreResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        browser::confirm_restore(&authorized_browser_root()?, &plan)
    })
    .await
    .map_err(|_| "還原工作中斷，請重新核對檔案")?
}

#[tauri::command]
pub(crate) async fn compare_authorized_directory(
    path: Vec<String>,
) -> Result<browser::DirectoryComparison, String> {
    tauri::async_runtime::spawn_blocking(move || {
        browser::compare(&authorized_browser_root()?, &path)
    })
    .await
    .map_err(|_| "目錄比對工作中斷")?
}
