pub mod api_router;
pub mod api_service;
pub mod web_dto;
pub mod web_service;
pub mod web_ui;

#[cfg(test)]
mod tests {
    /// 正常檔案頁掛載一般掃描預覽，由原生控制台進入。
    #[test]
    fn scm2001_unit_001_file_page_mounts_scan_preview() {
        let shell = include_str!("../../config/web_shell.rs");
        let files = shell
            .split_once("<h2 id=\"pet-files-title\">")
            .expect("應出現正式檔案頁")
            .1
            .split_once("</section>")
            .expect("應定位正式檔案頁結束")
            .0;
        assert!(files.contains("scm::scm2001::web_ui::ScanPreview"));
    }
}

#[cfg(test)]
mod duplicate_tests {
    /// 須由正式預覽畫面的獨立按鈕啟動內容比對。
    #[test]
    fn scm2001_unit_002_preview_has_duplicate_scan_action() {
        let page = include_str!("web_ui.rs");
        assert!(page.contains("掃描重複檔案"));
        assert!(page.contains("bridge::run_cancellable_duplicate_scan(&request.to_string())"));
        assert!(page.contains("bridge::cancel_file_scan(&request.to_string())"));
    }
}
