//! FIL2001 授權目錄瀏覽、檔案操作與還原的 IPC 包裝。
use crate::common::web::bridge::{call, encode, fetch, run};
use crate::fil::fil2001::api_dto::{RestorePlan, RestoreResult};
use js_sys::Promise;
use wasm_bindgen::prelude::*;

#[derive(Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    pub name: String,
    pub is_directory: bool,
    pub size_bytes: Option<u64>,
    pub modified_at: Option<u64>,
}

#[derive(serde::Deserialize)]
pub struct DirectoryListing {
    pub entries: Vec<DirectoryEntry>,
    pub skipped: usize,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonRow {
    pub original: Vec<String>,
    pub proposed: Vec<String>,
    pub size_bytes: u64,
}

#[derive(Clone, serde::Deserialize)]
pub struct DirectoryComparison {
    pub original: Vec<ComparisonRow>,
    pub organized: Vec<ComparisonRow>,
    pub duplicates: Vec<ComparisonRow>,
    pub skipped: usize,
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = browseAuthorizedDirectory)]
    fn browse_authorized_directory_js(path: JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = previewAuthorizedText)]
    fn preview_authorized_text_js(path: JsValue, name: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = createAuthorizedDirectory)]
    fn create_authorized_directory_js(path: JsValue, name: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = compareAuthorizedDirectory)]
    fn compare_authorized_directory_js(path: JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = renameAuthorizedEntry)]
    fn rename_authorized_entry_js(path: JsValue, from: &str, to: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = copyAuthorizedFile)]
    fn copy_authorized_file_js(path: JsValue, from: &str, to: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = copyAuthorizedFileToFolder)]
    fn copy_authorized_file_to_folder_js(
        from_path: JsValue,
        from: &str,
        to_path: JsValue,
        to: &str,
    ) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = moveAuthorizedFile)]
    fn move_authorized_file_js(
        from_path: JsValue,
        from: &str,
        to_path: JsValue,
        to: &str,
    ) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = trashAuthorizedFile)]
    fn trash_authorized_file_js(path: JsValue, name: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = previewAuthorizedRestore)]
    fn preview_authorized_restore_js(receipt: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = confirmAuthorizedRestore)]
    fn confirm_authorized_restore_js(plan: JsValue) -> Promise;
}

pub(crate) async fn browse_authorized_directory(
    path: &[String],
) -> Result<DirectoryListing, String> {
    let path = encode(path, "目錄路徑格式不正確")?;
    fetch(browse_authorized_directory_js(path), "目錄清單格式不正確").await
}

/// 透過原生 IPC 讀取文字內容；錯誤交由控制台顯示。
pub(crate) async fn preview_authorized_text(path: &[String], name: &str) -> Result<String, String> {
    let path = encode(path, "目錄路徑格式錯誤")?;
    call(preview_authorized_text_js(path, name))
        .await?
        .as_string()
        .ok_or_else(|| "文字預覽格式不正確".into())
}

pub(crate) async fn create_authorized_directory(path: &[String], name: &str) -> Result<(), String> {
    let path = encode(path, "目錄路徑格式錯誤")?;
    run(create_authorized_directory_js(path, name)).await
}

pub(crate) async fn compare_authorized_directory(
    path: &[String],
) -> Result<DirectoryComparison, String> {
    let path = encode(path, "目錄路徑格式不正確")?;
    fetch(compare_authorized_directory_js(path), "目錄比對格式不正確").await
}

pub(crate) async fn rename_authorized_entry(
    path: &[String],
    from: &str,
    to: &str,
) -> Result<(), String> {
    let path = encode(path, "目錄路徑格式錯誤")?;
    run(rename_authorized_entry_js(path, from, to)).await
}

pub(crate) async fn copy_authorized_file(
    path: &[String],
    from: &str,
    to: &str,
) -> Result<(), String> {
    let path = encode(path, "目錄路徑格式錯誤")?;
    run(copy_authorized_file_js(path, from, to)).await
}

pub(crate) async fn copy_authorized_file_to_folder(
    from_path: &[String],
    from: &str,
    to_path: &[String],
    to: &str,
) -> Result<(), String> {
    let from_path = encode(from_path, "來源路徑格式錯誤")?;
    let to_path = encode(to_path, "目的路徑格式錯誤")?;
    run(copy_authorized_file_to_folder_js(
        from_path, from, to_path, to,
    ))
    .await
}

pub(crate) async fn move_authorized_file(
    from_path: &[String],
    from: &str,
    to_path: &[String],
    to: &str,
) -> Result<(), String> {
    let from_path = encode(from_path, "來源路徑格式錯誤")?;
    let to_path = encode(to_path, "目的路徑格式錯誤")?;
    run(move_authorized_file_js(from_path, from, to_path, to)).await
}

pub(crate) async fn trash_authorized_file(path: &[String], name: &str) -> Result<String, String> {
    let path = encode(path, "目錄路徑格式錯誤")?;
    call(trash_authorized_file_js(path, name))
        .await?
        .as_string()
        .ok_or_else(|| "垃圾桶收據格式錯誤".into())
}

pub(crate) async fn preview_authorized_restore(receipt: &str) -> Result<RestorePlan, String> {
    fetch(preview_authorized_restore_js(receipt), "還原預覽格式錯誤").await
}

pub(crate) async fn confirm_authorized_restore(
    plan: &RestorePlan,
) -> Result<RestoreResult, String> {
    let plan = encode(plan, "還原確認格式錯誤")?;
    fetch(confirm_authorized_restore_js(plan), "還原結果格式錯誤").await
}
