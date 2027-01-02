//! 授權目錄掃描的共用契約；FIL2001 走訪檔案，SCM2001 管理工作與呈現。
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FilePreview {
    pub id: String,
    pub relative_path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SizeCandidateGroup {
    pub size_bytes: u64,
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScanWarning {
    pub relative_path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScanPreview {
    pub files: Vec<FilePreview>,
    pub duplicate_size_candidates: Vec<SizeCandidateGroup>,
    pub warnings: Vec<ScanWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub digest_sha256: String,
    pub size_bytes: u64,
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatePreview {
    pub groups: Vec<DuplicateGroup>,
    pub warnings: Vec<ScanWarning>,
}

/// 可取消的掃描能力；授權根與檔案走訪由實作負責。
pub(crate) trait ScanPort: Send + Sync {
    type Preview;

    fn scan(&self, cancelled: &dyn Fn() -> bool) -> Result<Self::Preview, ScanFailure>;
}

pub(crate) enum ScanFailure {
    Cancelled,
    Failed(String),
}
