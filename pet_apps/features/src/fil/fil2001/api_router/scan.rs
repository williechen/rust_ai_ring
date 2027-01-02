//! 供 SCM2001 使用的授權目錄掃描實作。
use crate::common::scan::{DuplicatePreview, ScanFailure, ScanPort, ScanPreview};
use crate::fil::fil2001::api_router::organizer::{self, AuthorizedRoot, FileOrganizerError};

fn authorized_root() -> Result<AuthorizedRoot, ScanFailure> {
    let path = std::env::var("PET_AUTHORIZED_ROOT")
        .map_err(|_| ScanFailure::Failed("尚未設定授權掃描目錄".into()))?;
    AuthorizedRoot::new(path).map_err(|e| ScanFailure::Failed(format!("無法使用授權掃描目錄：{e}")))
}

fn failure(message: &'static str) -> impl Fn(FileOrganizerError) -> ScanFailure {
    move |error| match error {
        FileOrganizerError::Cancelled => ScanFailure::Cancelled,
        _ => ScanFailure::Failed(message.into()),
    }
}

/// 一般掃描：列出檔案與同大小候選。
pub(crate) struct AuthorizedFileScan;

impl ScanPort for AuthorizedFileScan {
    type Preview = ScanPreview;

    fn scan(&self, cancelled: &dyn Fn() -> bool) -> Result<ScanPreview, ScanFailure> {
        organizer::scan_preview_cancellable(&authorized_root()?, cancelled)
            .map_err(failure("無法掃描授權目錄"))
    }
}

/// 重複掃描：同大小候選再以內容雜湊分組。
pub(crate) struct AuthorizedDuplicateScan;

impl ScanPort for AuthorizedDuplicateScan {
    type Preview = DuplicatePreview;

    fn scan(&self, cancelled: &dyn Fn() -> bool) -> Result<DuplicatePreview, ScanFailure> {
        let scan = organizer::scan_cancellable(&authorized_root()?, cancelled)
            .map_err(failure("無法掃描授權目錄"))?;
        organizer::duplicate_preview_cancellable(&scan, cancelled)
            .map_err(failure("無法掃描重複檔案"))
    }
}
