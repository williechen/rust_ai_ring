//! SCM2001 可取消掃描的原生入口。
use crate::common::scan::{DuplicatePreview, ScanPort, ScanPreview};
use crate::scm::scm2001::api_service::scan_jobs::ScanJobs;
use std::sync::Arc;
use tauri::{State, WebviewWindow};

/// 由組裝入口注入的掃描實作。
pub(crate) struct ScanSources {
    pub(crate) files: Arc<dyn ScanPort<Preview = ScanPreview>>,
    pub(crate) duplicates: Arc<dyn ScanPort<Preview = DuplicatePreview>>,
}

/// 掃描只能由控制台發起，要求編號限 1 至 20 位數字。
fn accepts(window: &WebviewWindow, request_id: &str) -> bool {
    window.label() == "main"
        && (1..=20).contains(&request_id.len())
        && request_id.bytes().all(|b| b.is_ascii_digit())
}

#[tauri::command]
pub(crate) async fn run_cancellable_file_scan(
    window: WebviewWindow,
    jobs: State<'_, ScanJobs>,
    sources: State<'_, ScanSources>,
    request_id: String,
) -> Result<Option<ScanPreview>, String> {
    if !accepts(&window, &request_id) {
        return Err("無法辨識一般掃描要求".into());
    }
    let job = jobs.start(request_id)?;
    let source = sources.files.clone();
    tauri::async_runtime::spawn_blocking(move || job.run(source.as_ref()))
        .await
        .map_err(|_| "掃描工作中斷")?
}

#[tauri::command]
pub(crate) async fn run_cancellable_duplicate_scan(
    window: WebviewWindow,
    jobs: State<'_, ScanJobs>,
    sources: State<'_, ScanSources>,
    request_id: String,
) -> Result<Option<DuplicatePreview>, String> {
    if !accepts(&window, &request_id) {
        return Err("無法辨識重複檔案掃描要求".into());
    }
    let job = jobs.start(request_id)?;
    let source = sources.duplicates.clone();
    tauri::async_runtime::spawn_blocking(move || job.run(source.as_ref()))
        .await
        .map_err(|_| "重複檔案掃描工作中斷")?
}

#[tauri::command]
pub(crate) fn cancel_file_scan(
    window: WebviewWindow,
    jobs: State<'_, ScanJobs>,
    request_id: String,
) -> Result<bool, String> {
    if window.label() != "main" {
        return Err("請從控制台取消掃描".into());
    }
    Ok(jobs.cancel(&request_id))
}
