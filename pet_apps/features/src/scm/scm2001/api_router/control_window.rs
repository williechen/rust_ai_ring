//! SCM2001 控制台視窗與結束程式的原生入口。
use tauri::Manager;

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
