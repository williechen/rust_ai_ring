//! SCM2001 可取消掃描請求的 IPC 包裝；呼叫端不顯示原生錯誤內容。
use crate::common::web::bridge::{call, fetch};
use crate::scm::scm2001::web_dto::duplicate::DuplicatePreviewView;
use crate::scm::scm2001::web_dto::scan::FileScanView;
use js_sys::Promise;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = runCancellableFileScan)]
    fn run_cancellable_file_scan_js(request_id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = cancelFileScan)]
    fn cancel_file_scan_js(request_id: &str) -> Promise;
    #[wasm_bindgen(js_namespace = window, js_name = runCancellableDuplicateScan)]
    fn run_cancellable_duplicate_scan_js(request_id: &str) -> Promise;
}

/// 讀取原生重複檔案掃描的呈現資料。
pub(crate) async fn run_cancellable_duplicate_scan(
    request_id: &str,
) -> Result<Option<DuplicatePreviewView>, ()> {
    fetch(run_cancellable_duplicate_scan_js(request_id), "")
        .await
        .map_err(|_| ())
}

pub(crate) async fn run_cancellable_file_scan(
    request_id: &str,
) -> Result<Option<FileScanView>, ()> {
    fetch(run_cancellable_file_scan_js(request_id), "")
        .await
        .map_err(|_| ())
}

pub(crate) async fn cancel_file_scan(request_id: &str) -> Result<bool, ()> {
    call(cancel_file_scan_js(request_id))
        .await
        .map_err(|_| ())?
        .as_bool()
        .ok_or(())
}
