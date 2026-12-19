use crate::fil::fil2001::api_router::organizer::AuthorizedRoot;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectoryEntry {
    name: String,
    is_directory: bool,
    size_bytes: Option<u64>,
    modified_at: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectoryListing {
    entries: Vec<DirectoryEntry>,
    skipped: usize,
}

#[cfg(target_os = "linux")]
fn open_relative(
    root: &AuthorizedRoot,
    path: &[String],
    directory: bool,
) -> Result<std::fs::File, String> {
    use std::ffi::CString;
    use std::ffi::OsStr;
    use std::fs::File;
    use std::os::fd::AsRawFd;
    use std::os::fd::FromRawFd;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Component;
    use std::path::Path;

    if path.iter().any(|name| {
        let mut parts = Path::new(name).components();
        !matches!(parts.next(), Some(Component::Normal(part)) if part == OsStr::new(name))
            || parts.next().is_some()
            || name.contains('\0')
    }) {
        return Err("只能開啟授權目錄內的子目錄".into());
    }

    // 逐層以已開啟的目錄定位，避免檢查後路徑被替換成符號連結。
    let mut folder = File::open("/").map_err(|_| "無法開啟授權目錄")?;
    let authorized = root
        .path()
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name),
            _ => None,
        });
    let mut segments = authorized.chain(path.iter().map(OsStr::new)).peekable();
    while let Some(segment) = segments.next() {
        let mode = if directory || segments.peek().is_some() {
            libc::O_DIRECTORY
        } else {
            libc::O_NONBLOCK
        };
        let name = CString::new(segment.as_bytes()).map_err(|_| "目錄名稱無效")?;
        // name 以 NUL 結尾，folder 的描述符在此呼叫期間仍有效。
        let fd = unsafe {
            libc::openat(
                folder.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | mode | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err("無法開啟這個目錄，請確認授權或重新整理".into());
        }
        // openat 成功傳回由這個 File 唯一持有的描述符。
        folder = unsafe { File::from_raw_fd(fd) };
    }

    Ok(folder)
}

#[cfg(target_os = "linux")]
pub(crate) fn create_directory(
    root: &AuthorizedRoot,
    path: &[String],
    name: &str,
) -> Result<(), String> {
    use std::ffi::CString;
    use std::os::fd::AsRawFd;

    if name.is_empty()
        || name.trim() != name
        || name == "."
        || name == ".."
        || name.len() > 255
        || name.contains(['/', '\\', '\0'])
    {
        return Err("資料夾名稱無效，請輸入單一名稱".into());
    }
    let parent = open_relative(root, path, true)?;
    let name = CString::new(name).map_err(|_| "資料夾名稱無效")?;
    // 由已開啟的授權目錄建立新項目，同名檔案或連結一律拒絕。
    let result = unsafe { libc::mkdirat(parent.as_raw_fd(), name.as_ptr(), 0o700) };
    if result != 0 {
        return Err(
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::AlreadyExists {
                "已有同名項目，請使用其他名稱".into()
            } else {
                "無法建立資料夾，請檢查授權與磁碟空間".into()
            },
        );
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn create_directory(_: &AuthorizedRoot, _: &[String], _: &str) -> Result<(), String> {
    Err("這個平台目前無法安全建立授權資料夾".into())
}

#[cfg(target_os = "linux")]
pub(crate) fn copy_file(
    root: &AuthorizedRoot,
    path: &[String],
    from: &str,
    to: &str,
) -> Result<(), String> {
    copy_file_to_folder(root, path, from, path, to)
}

#[cfg(target_os = "linux")]
pub(crate) fn copy_file_to_folder(
    root: &AuthorizedRoot,
    from_path: &[String],
    from: &str,
    to_path: &[String],
    to: &str,
) -> Result<(), String> {
    use std::ffi::CString;
    use std::io::Write;
    use std::os::fd::{AsRawFd, FromRawFd};

    let valid = |name: &str| {
        !name.is_empty()
            && name.trim() == name
            && name != "."
            && name != ".."
            && name.len() <= 255
            && !name.contains(['/', '\\', '\0'])
    };
    if !valid(from) || !valid(to) || (from_path == to_path && from == to) {
        return Err("請指定不同且有效的檔案名稱".into());
    }
    if from_path.first().is_some_and(|part| part == ".pet-trash")
        || to_path.first().is_some_and(|part| part == ".pet-trash")
    {
        return Err("垃圾桶檔案必須依收據還原".into());
    }
    let parent = open_relative(root, to_path, true)?;
    let mut source_path = from_path.to_vec();
    source_path.push(from.to_owned());
    let mut source = open_relative(root, &source_path, false)?;
    if !source.metadata().map_err(|_| "無法讀取來源檔案")?.is_file() {
        return Err("只能複製一般檔案".into());
    }
    let name = CString::new(to).map_err(|_| "目的名稱無效")?;
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600,
        )
    };
    if fd < 0 {
        return Err(
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::AlreadyExists {
                "已有同名項目，請使用其他名稱".into()
            } else {
                "無法建立目的檔案".into()
            },
        );
    }
    let mut destination = unsafe { std::fs::File::from_raw_fd(fd) };
    let result = std::io::copy(&mut source, &mut destination)
        .and_then(|_| destination.flush())
        .and_then(|_| destination.sync_all());
    if result.is_err() {
        drop(destination);
        unsafe { libc::unlinkat(parent.as_raw_fd(), name.as_ptr(), 0) };
        return Err("複製失敗，未保留不完整檔案".into());
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn copy_file(_: &AuthorizedRoot, _: &[String], _: &str, _: &str) -> Result<(), String> {
    Err("這個平台目前無法安全複製授權檔案".into())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn copy_file_to_folder(
    _: &AuthorizedRoot,
    _: &[String],
    _: &str,
    _: &[String],
    _: &str,
) -> Result<(), String> {
    Err("這個平台目前無法安全跨目錄複製授權檔案".into())
}

#[cfg(target_os = "linux")]
pub(crate) fn move_file(
    root: &AuthorizedRoot,
    from_path: &[String],
    from: &str,
    to_path: &[String],
    to: &str,
) -> Result<(), String> {
    use std::ffi::CString;
    use std::os::fd::AsRawFd;

    let valid = |name: &str| {
        !name.is_empty()
            && name.trim() == name
            && name != "."
            && name != ".."
            && name.len() <= 255
            && !name.contains(['/', '\\', '\0'])
    };
    if !valid(from) || !valid(to) || from_path == to_path {
        return Err("請指定授權根目錄內不同資料夾及有效檔名".into());
    }
    let source_parent = open_relative(root, from_path, true)?;
    let destination_parent = open_relative(root, to_path, true)?;
    let mut source_path = from_path.to_vec();
    source_path.push(from.to_owned());
    let source = open_relative(root, &source_path, false)?;
    if !source.metadata().map_err(|_| "無法讀取來源檔案")?.is_file() {
        return Err("只能移動一般檔案".into());
    }
    let original = CString::new(from).map_err(|_| "來源名稱無效")?;
    let target = CString::new(to).map_err(|_| "目的名稱無效")?;
    let result = unsafe {
        libc::renameat2(
            source_parent.as_raw_fd(),
            original.as_ptr(),
            destination_parent.as_raw_fd(),
            target.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result != 0 {
        return Err(
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::AlreadyExists {
                "已有同名項目，請使用其他名稱".into()
            } else {
                "移動失敗，請確認來源、目的目錄與磁碟權限".into()
            },
        );
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[derive(serde::Deserialize, serde::Serialize)]
struct TrashOrigin {
    path: Vec<String>,
    name: String,
    // Pre-restore receipts have no digest and cannot authorize an inverse operation.
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    file_identity: Option<String>,
}

#[cfg(target_os = "linux")]
fn inode_identity(file: &std::fs::File) -> Result<String, String> {
    use std::os::unix::fs::MetadataExt;
    let md = file.metadata().map_err(|_| "無法核對檔案身分")?;
    Ok(format!("{}:{}", md.dev(), md.ino()))
}

#[cfg(target_os = "linux")]
fn trash_identity(mut file: std::fs::File) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    if !file.metadata().map_err(|_| "無法查核檔案")?.is_file() {
        return Err("只能處理一般檔案".into());
    }
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut bytes).map_err(|_| "無法讀取檔案內容")?;
        if count == 0 {
            break;
        }
        hash.update(&bytes[..count]);
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[cfg(target_os = "linux")]
fn checked_trash_origin(root: &AuthorizedRoot, receipt: &str) -> Result<TrashOrigin, String> {
    use std::io::Read;
    let parsed = uuid::Uuid::parse_str(receipt).map_err(|_| "收據代碼無效")?;
    if parsed.get_version_num() != 4 || parsed.to_string() != receipt {
        return Err("收據代碼無效".into());
    }
    let file = open_relative(
        root,
        &[".pet-trash".into(), receipt.into(), "origin.json".into()],
        false,
    )?;
    if !file.metadata().map_err(|_| "無法讀取收據")?.is_file() {
        return Err("收據無效".into());
    }
    const MAX_RECEIPT: u64 = 64 * 1024;
    let mut bytes = Vec::new();
    file.take(MAX_RECEIPT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "無法讀取收據")?;
    if bytes.len() as u64 > MAX_RECEIPT {
        return Err("收據過長".into());
    }
    let origin: TrashOrigin = serde_json::from_slice(&bytes).map_err(|_| "收據格式無效")?;
    let Some(expected) = origin.sha256.as_ref() else {
        return Err("舊收據沒有內容證據，不能自動還原".into());
    };
    if origin.path.iter().any(|part| part == ".pet-trash")
        || origin.name == ".pet-trash"
        || expected.len() != 64
        || !expected.bytes().all(|x| x.is_ascii_hexdigit())
    {
        return Err("收據目的地或內容證據無效".into());
    }
    let content = open_relative(
        root,
        &[".pet-trash".into(), receipt.into(), "content".into()],
        false,
    )?;
    let observed_identity = inode_identity(&content)?;
    let observed = trash_identity(content)?;
    if observed != *expected || origin.file_identity.as_deref() != Some(observed_identity.as_str())
    {
        return Err("桶內檔案已變更，不能還原".into());
    }
    Ok(origin)
}

#[cfg(target_os = "linux")]
fn restore_plan(
    root: &AuthorizedRoot,
    receipt: &str,
    operation: String,
) -> Result<super::super::api_dto::RestorePlan, String> {
    use std::os::unix::fs::MetadataExt;
    let metadata = open_relative(root, &[], true)?
        .metadata()
        .map_err(|_| "無法核對授權根")?;
    let origin = checked_trash_origin(root, receipt)?;
    let parent_identity = inode_identity(&open_relative(root, &origin.path, true)?)?;
    let Some(digest) = origin.sha256 else {
        return Err("舊收據不能自動還原".into());
    };
    Ok(super::super::api_dto::RestorePlan {
        operation,
        receipt: receipt.into(),
        path: origin.path,
        name: origin.name,
        digest,
        root_identity: format!("{}:{}", metadata.dev(), metadata.ino()),
        parent_identity,
    })
}

#[cfg(target_os = "linux")]
pub(crate) fn preview_restore(
    root: &AuthorizedRoot,
    receipt: &str,
) -> Result<super::super::api_dto::RestorePlan, String> {
    restore_plan(root, receipt, uuid::Uuid::new_v4().to_string())
}

#[cfg(target_os = "linux")]
pub(crate) fn confirm_restore(
    root: &AuthorizedRoot,
    plan: &super::super::api_dto::RestorePlan,
) -> Result<super::super::api_dto::RestoreResult, String> {
    use std::ffi::CString;
    use std::io::Write;
    use std::os::fd::{AsRawFd, FromRawFd};

    let operation = uuid::Uuid::parse_str(&plan.operation).map_err(|_| "還原確認代碼無效")?;
    if operation.get_version_num() != 4 || operation.to_string() != plan.operation {
        return Err("還原確認代碼無效".into());
    }
    let verified = restore_plan(root, &plan.receipt, plan.operation.clone())?;
    if verified != *plan {
        return Err("原檔、目的地或授權已改變，請重新確認".into());
    }
    let source = vec![".pet-trash".into(), plan.receipt.clone()];
    let bin = open_relative(root, &source, true)?;
    let label =
        CString::new(format!("restore-{}.json", plan.operation)).map_err(|_| "還原收據名稱無效")?;
    let blob=serde_json::to_vec(&serde_json::json!({"operation":plan.operation,"original_receipt":plan.receipt,"state":"restored"}))
        .map_err(|_|"無法準備還原收據")?;
    let fd = unsafe {
        libc::openat(
            bin.as_raw_fd(),
            label.as_ptr(),
            libc::O_WRONLY | libc::O_NOFOLLOW | libc::O_CREAT | libc::O_EXCL | libc::O_CLOEXEC,
            0o600,
        )
    };
    if fd < 0 {
        return Err("無法建立專用還原收據".into());
    }
    let mut record = unsafe { std::fs::File::from_raw_fd(fd) };
    if let Err(error) = move_file(root, &source, "content", &verified.path, &verified.name) {
        drop(record);
        unsafe { libc::unlinkat(bin.as_raw_fd(), label.as_ptr(), 0) };
        return Err(error);
    }
    let receipt_saved = record
        .write_all(&blob)
        .and_then(|_| record.sync_all())
        .is_ok();
    Ok(super::super::api_dto::RestoreResult {
        operation: plan.operation.clone(),
        receipt_saved,
    })
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn preview_restore(
    _: &AuthorizedRoot,
    _: &str,
) -> Result<super::super::api_dto::RestorePlan, String> {
    Err("此平台尚不支援安全還原".into())
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn confirm_restore(
    _: &AuthorizedRoot,
    _: &super::super::api_dto::RestorePlan,
) -> Result<super::super::api_dto::RestoreResult, String> {
    Err("此平台尚不支援安全還原".into())
}

#[cfg(target_os = "linux")]
pub(crate) fn trash_file(
    root: &AuthorizedRoot,
    path: &[String],
    name: &str,
) -> Result<String, String> {
    use std::ffi::CString;
    use std::io::Write;
    use std::os::fd::{AsRawFd, FromRawFd};

    if name.is_empty()
        || name.trim() != name
        || name == "."
        || name == ".."
        || name.len() > 255
        || name.contains(['/', '\\', '\0'])
        || path.iter().any(|part| part == ".pet-trash")
    {
        return Err("檔案名稱或來源目錄無效".into());
    }
    let mut source_path = path.to_vec();
    source_path.push(name.to_owned());
    let source = open_relative(root, &source_path, false)?;
    let file_identity = inode_identity(&source)?;
    let sha256 = trash_identity(source)?;
    if create_directory(root, &[], ".pet-trash").is_err() {
        open_relative(root, &[".pet-trash".into()], true)?;
    }
    let receipt = uuid::Uuid::new_v4().to_string();
    create_directory(root, &[".pet-trash".into()], &receipt)?;
    let bin = open_relative(root, &[".pet-trash".into(), receipt.clone()], true)?;
    let metadata_name = CString::new("origin.json").unwrap();
    let fd = unsafe {
        libc::openat(
            bin.as_raw_fd(),
            metadata_name.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600,
        )
    };
    if fd < 0 {
        return Err("無法建立垃圾桶收據".into());
    }
    let mut metadata = unsafe { std::fs::File::from_raw_fd(fd) };
    let receipt_data = serde_json::to_vec(&TrashOrigin {
        path: path.to_vec(),
        name: name.to_owned(),
        sha256: Some(sha256),
        file_identity: Some(file_identity),
    })
    .map_err(|_| "無法記錄檔案來源")?;
    if metadata
        .write_all(&receipt_data)
        .and_then(|_| metadata.sync_all())
        .is_err()
    {
        return Err("無法儲存垃圾桶收據".into());
    }
    drop(metadata);
    let destination = vec![".pet-trash".into(), receipt.clone()];
    if let Err(error) = move_file(root, path, name, &destination, "content") {
        unsafe { libc::unlinkat(bin.as_raw_fd(), metadata_name.as_ptr(), 0) };
        let trash = open_relative(root, &[".pet-trash".into()], true)?;
        let receipt_name = CString::new(receipt.as_str()).unwrap();
        unsafe { libc::unlinkat(trash.as_raw_fd(), receipt_name.as_ptr(), libc::AT_REMOVEDIR) };
        return Err(error);
    }
    Ok(receipt)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn trash_file(_: &AuthorizedRoot, _: &[String], _: &str) -> Result<String, String> {
    Err("這個平台目前無法安全使用授權檔案垃圾桶".into())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn move_file(
    _: &AuthorizedRoot,
    _: &[String],
    _: &str,
    _: &[String],
    _: &str,
) -> Result<(), String> {
    Err("這個平台目前無法安全移動授權檔案".into())
}

#[cfg(target_os = "linux")]
pub(crate) fn rename_entry(
    root: &AuthorizedRoot,
    path: &[String],
    from: &str,
    to: &str,
) -> Result<(), String> {
    use std::ffi::CString;
    use std::os::fd::AsRawFd;

    let valid = |name: &str| {
        !name.is_empty()
            && name.trim() == name
            && name != "."
            && name != ".."
            && name.len() <= 255
            && !name.contains(['/', '\\', '\0'])
    };
    if !valid(from) || !valid(to) {
        return Err("名稱無效，請輸入單一檔案或資料夾名稱".into());
    }
    if from == to {
        return Err("新名稱與原名稱相同".into());
    }
    let parent = open_relative(root, path, true)?;
    let mut original = path.to_vec();
    original.push(from.to_owned());
    let item = open_relative(root, &original, false)?;
    let metadata = item.metadata().map_err(|_| "無法讀取原項目")?;
    if !metadata.is_file() && !metadata.is_dir() {
        return Err("只能重新命名一般檔案或資料夾".into());
    }
    let from = CString::new(from).map_err(|_| "原名稱無效")?;
    let to = CString::new(to).map_err(|_| "新名稱無效")?;
    // 兩端使用同一已開啟授權目錄，原子拒絕覆寫既有目的地，且不跟隨項目連結。
    let result = unsafe {
        libc::renameat2(
            parent.as_raw_fd(),
            from.as_ptr(),
            parent.as_raw_fd(),
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result != 0 {
        return Err(
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::AlreadyExists {
                "已有同名項目，請使用其他名稱".into()
            } else {
                "無法重新命名，請確認項目仍存在及目錄授權".into()
            },
        );
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn rename_entry(
    _: &AuthorizedRoot,
    _: &[String],
    _: &str,
    _: &str,
) -> Result<(), String> {
    Err("這個平台目前無法安全重新命名授權項目".into())
}

#[cfg(target_os = "linux")]
pub(crate) fn browse(root: &AuthorizedRoot, path: &[String]) -> Result<DirectoryListing, String> {
    use std::fs;
    use std::os::fd::AsRawFd;
    use std::time::UNIX_EPOCH;

    let folder = open_relative(root, path, true)?;
    let stable = format!("/proc/self/fd/{}", folder.as_raw_fd());
    let mut entries = Vec::new();
    let mut skipped = 0;
    for entry in fs::read_dir(stable).map_err(|_| "無法列出目錄內容")? {
        let Ok(entry) = entry else {
            skipped += 1;
            continue;
        };
        let Ok(name) = entry.file_name().into_string() else {
            skipped += 1;
            continue;
        };
        if path.is_empty() && name == ".pet-trash" {
            continue;
        }
        let Ok(metadata) = fs::symlink_metadata(entry.path()) else {
            skipped += 1;
            continue;
        };
        if !metadata.is_file() && !metadata.is_dir() {
            skipped += 1;
            continue;
        }
        entries.push(DirectoryEntry {
            name,
            is_directory: metadata.is_dir(),
            size_bytes: metadata.is_file().then(|| metadata.len()),
            modified_at: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|elapsed| elapsed.as_secs()),
        });
    }
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(DirectoryListing { entries, skipped })
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn browse(_: &AuthorizedRoot, _: &[String]) -> Result<DirectoryListing, String> {
    Err("這個平台目前無法安全瀏覽授權目錄".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComparisonRow {
    original: Vec<String>,
    proposed: Vec<String>,
    size_bytes: u64,
}

#[derive(Serialize)]
pub(crate) struct DirectoryComparison {
    original: Vec<ComparisonRow>,
    organized: Vec<ComparisonRow>,
    duplicates: Vec<ComparisonRow>,
    skipped: usize,
}

#[cfg(target_os = "linux")]
pub(crate) fn compare(
    root: &AuthorizedRoot,
    path: &[String],
) -> Result<DirectoryComparison, String> {
    use std::collections::BTreeMap;
    use std::path::Path;

    let mut result = DirectoryComparison {
        original: Vec::new(),
        organized: Vec::new(),
        duplicates: Vec::new(),
        skipped: 0,
    };
    let mut pending = vec![Vec::<String>::new()];
    let mut sizes = BTreeMap::<u64, Vec<usize>>::new();
    while let Some(relative) = pending.pop() {
        let target: Vec<_> = path.iter().chain(&relative).cloned().collect();
        let listing = match browse(root, &target) {
            Ok(listing) => listing,
            Err(message) if relative.is_empty() => return Err(message),
            Err(_) => {
                result.skipped += 1;
                continue;
            }
        };
        result.skipped += listing.skipped;
        for item in listing.entries {
            let mut original = relative.clone();
            original.push(item.name.clone());
            if item.is_directory {
                pending.push(original);
                continue;
            }
            let Some(size_bytes) = item.size_bytes else {
                continue;
            };
            let extension = Path::new(&item.name)
                .extension()
                .and_then(|part| part.to_str())
                .filter(|part| !part.is_empty())
                .map(|part| part.to_lowercase())
                .unwrap_or_else(|| "無副檔名".into());
            let mut proposed = vec![extension];
            proposed.extend(original.clone());
            result.organized.push(ComparisonRow {
                original: original.clone(),
                proposed,
                size_bytes,
            });
            sizes
                .entry(size_bytes)
                .or_default()
                .push(result.original.len());
            result.original.push(ComparisonRow {
                original,
                proposed: Vec::new(),
                size_bytes,
            });
        }
    }

    for (size_bytes, rows) in sizes.into_iter().filter(|(_, group)| group.len() > 1) {
        let mut digests = BTreeMap::<String, Vec<usize>>::new();
        for index in rows {
            let original = &result.original[index].original;
            let target: Vec<_> = path.iter().chain(original).cloned().collect();
            match current_digest(root, &target, size_bytes) {
                Ok(digest) => digests.entry(digest).or_default().push(index),
                Err(_) => result.skipped += 1,
            }
        }
        for (digest, group) in digests.into_iter().filter(|(_, group)| group.len() > 1) {
            for index in group {
                let original = result.original[index].original.clone();
                let mut proposed = vec![digest.clone()];
                proposed.extend(original.clone());
                result.duplicates.push(ComparisonRow {
                    original,
                    proposed,
                    size_bytes,
                });
            }
        }
    }

    result
        .original
        .sort_by(|left, right| left.original.cmp(&right.original));
    result
        .organized
        .sort_by(|left, right| left.proposed.cmp(&right.proposed));
    result
        .duplicates
        .sort_by(|left, right| left.proposed.cmp(&right.proposed));
    Ok(result)
}

#[cfg(target_os = "linux")]
fn current_digest(root: &AuthorizedRoot, path: &[String], size: u64) -> Result<String, String> {
    let file = open_relative(root, path, false)?;
    let before = file.metadata().map_err(|_| "無法核對檔案")?;
    if !before.is_file() || before.len() != size {
        return Err("檔案已變更".into());
    }
    let digest = crate::fil::fil2001::api_router::organizer::sha256_reader(&file)
        .map_err(|_| "無法讀取檔案")?;
    let after = file.metadata().map_err(|_| "無法核對檔案")?;
    if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
        return Err("檔案已變更".into());
    }
    Ok(digest)
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn compare(_: &AuthorizedRoot, _: &[String]) -> Result<DirectoryComparison, String> {
    Err("這個平台目前無法安全比對授權目錄".into())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use crate::fil::fil2001::api_router::browser::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn fil2001_integration_001_copy_keeps_source_and_refuses_links_or_overwrite() {
        let path = std::env::temp_dir().join(format!("pet-copy-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("來源"), b"original contents").unwrap();
        fs::write(path.join("已存在"), b"untouched").unwrap();
        symlink("/etc/passwd", path.join("連結")).unwrap();
        let root = crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path).unwrap();
        assert!(copy_file(&root, &[], "連結", "連結副本").is_err());
        assert!(copy_file(&root, &[], "來源", "已存在").is_err());
        assert!(copy_file(&root, &["連結".into()], "來源", "外部").is_err());
        assert!(copy_file(&root, &[], "來源", "../越界").is_err());
        copy_file(&root, &[], "來源", "副本").unwrap();
        assert_eq!(
            fs::read(path.join("來源")).unwrap(),
            fs::read(path.join("副本")).unwrap()
        );
        assert_eq!(fs::read(path.join("已存在")).unwrap(), b"untouched");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn fil2001_integration_002_move_across_authorized_folders_without_overwrite() {
        let path = std::env::temp_dir().join(format!("pet-move-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(path.join("來源")).unwrap();
        fs::create_dir_all(path.join("目的")).unwrap();
        fs::write(path.join("來源/檔案"), b"original").unwrap();
        fs::write(path.join("目的/已存在"), b"untouched").unwrap();
        symlink("/tmp", path.join("連結")).unwrap();
        let root = crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path).unwrap();
        assert!(move_file(&root, &["來源".into()], "檔案", &["連結".into()], "外部").is_err());
        assert!(move_file(&root, &["來源".into()], "檔案", &["目的".into()], "已存在").is_err());
        assert!(move_file(&root, &["來源".into()], "檔案", &["目的".into()], "../越界").is_err());
        assert_eq!(fs::read(path.join("來源/檔案")).unwrap(), b"original");
        assert_eq!(fs::read(path.join("目的/已存在")).unwrap(), b"untouched");
        move_file(&root, &["來源".into()], "檔案", &["目的".into()], "檔案").unwrap();
        assert!(!path.join("來源/檔案").exists());
        assert_eq!(fs::read(path.join("目的/檔案")).unwrap(), b"original");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn fil2001_integration_005_copy_to_other_authorized_folder_keeps_source() {
        let path = std::env::temp_dir().join(format!("pet-copy-folder-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(path.join("來源")).unwrap();
        fs::create_dir_all(path.join("目的")).unwrap();
        fs::write(path.join("來源/檔案"), b"original").unwrap();
        fs::write(path.join("目的/已存在"), b"untouched").unwrap();
        symlink("/tmp", path.join("連結")).unwrap();
        let root = crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path).unwrap();
        assert!(
            copy_file_to_folder(&root, &["來源".into()], "檔案", &["連結".into()], "外部").is_err()
        );
        assert!(
            copy_file_to_folder(&root, &["來源".into()], "檔案", &["目的".into()], "已存在")
                .is_err()
        );
        assert!(
            copy_file_to_folder(&root, &["來源".into()], "檔案", &["目的".into()], "../越界")
                .is_err()
        );
        assert!(
            copy_file_to_folder(
                &root,
                &[".pet-trash".into()],
                "檔案",
                &["目的".into()],
                "外部"
            )
            .is_err()
        );
        assert_eq!(fs::read(path.join("來源/檔案")).unwrap(), b"original");
        assert_eq!(fs::read(path.join("目的/已存在")).unwrap(), b"untouched");
        copy_file_to_folder(&root, &["來源".into()], "檔案", &["目的".into()], "副本").unwrap();
        assert_eq!(fs::read(path.join("來源/檔案")).unwrap(), b"original");
        assert_eq!(fs::read(path.join("目的/副本")).unwrap(), b"original");
        fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn directory_creation_is_atomic_and_keeps_the_authorized_boundary() {
        let path = std::env::temp_dir().join(format!("pet-mkdir-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(path.join("子目錄")).unwrap();
        symlink("/tmp", path.join("越權連結")).unwrap();
        let root = crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path).unwrap();
        for invalid in ["", ".", "..", "../外部", "/tmp", "a/b", "a\\b", " a", "a\0"] {
            assert!(create_directory(&root, &[], invalid).is_err());
        }
        assert!(create_directory(&root, &["越權連結".into()], "不得建立").is_err());
        let create = || {
            let root =
                crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path).unwrap();
            create_directory(&root, &["子目錄".into()], "並行資料夾")
        };
        let results = std::thread::scope(|scope| {
            let a = scope.spawn(&create);
            let b = scope.spawn(&create);
            [a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert!(path.join("子目錄/並行資料夾").is_dir());
        fs::write(path.join("檔案"), b"keep").unwrap();
        assert!(create_directory(&root, &[], "檔案").is_err());
        assert_eq!(fs::read(path.join("檔案")).unwrap(), b"keep");
        fs::remove_dir_all(path).unwrap();
    }

    #[cfg(all(test, target_os = "linux"))]
    mod rename_tests {
        use crate::fil::fil2001::api_router::browser::tests::*;
        use std::fs;
        use std::os::unix::fs::symlink;

        #[test]
        fn rename_refuses_links_traversal_and_overwrite_and_keeps_contents() {
            let path = std::env::temp_dir().join(format!("pet-rename-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(path.join("子目錄")).unwrap();
            fs::write(path.join("原檔"), b"keep").unwrap();
            fs::write(path.join("同名"), b"untouched").unwrap();
            symlink("/tmp", path.join("連結")).unwrap();
            let root =
                crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path).unwrap();
            for bad in ["", ".", "..", "../外部", "a/b", "a\\b", " a"] {
                assert!(rename_entry(&root, &[], "原檔", bad).is_err());
            }
            assert!(rename_entry(&root, &[], "連結", "新連結").is_err());
            assert!(rename_entry(&root, &["連結".into()], "原檔", "新檔").is_err());
            assert!(rename_entry(&root, &[], "原檔", "同名").is_err());
            assert_eq!(fs::read(path.join("同名")).unwrap(), b"untouched");
            rename_entry(&root, &[], "原檔", "新檔").unwrap();
            assert!(!path.join("原檔").exists());
            assert_eq!(fs::read(path.join("新檔")).unwrap(), b"keep");
            rename_entry(&root, &[], "子目錄", "新目錄").unwrap();
            assert!(path.join("新目錄").is_dir());
            fs::remove_dir_all(path).unwrap();
        }
        #[test]
        fn competing_renames_have_one_winner_without_overwrite() {
            let path =
                std::env::temp_dir().join(format!("pet-rename-race-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            fs::write(path.join("甲"), b"A").unwrap();
            fs::write(path.join("乙"), b"B").unwrap();
            let results = std::thread::scope(|scope| {
                let rename = |from| {
                    rename_entry(
                        &crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path)
                            .unwrap(),
                        &[],
                        from,
                        "共同目的地",
                    )
                };
                let a = scope.spawn(move || rename("甲"));
                let b = scope.spawn(move || rename("乙"));
                [a.join().unwrap(), b.join().unwrap()]
            });
            assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
            let content = fs::read(path.join("共同目的地")).unwrap();
            assert!(content == b"A" || content == b"B");
            assert_ne!(path.join("甲").exists(), path.join("乙").exists());
            fs::remove_dir_all(path).unwrap();
        }
    }

    #[test]
    fn browsing_keeps_paths_relative_and_refuses_links_and_traversal() {
        let root = std::env::temp_dir().join(format!("pet-browse-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("子目錄")).unwrap();
        fs::write(root.join("子目錄").join("檔案.txt"), b"abc").unwrap();
        symlink("/etc", root.join("外部")).unwrap();
        let granted =
            crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&root).unwrap();
        let home = browse(&granted, &[]).unwrap();
        assert_eq!(home.skipped, 1);
        assert_eq!(home.entries[0].name, "子目錄");
        assert!(home.entries[0].is_directory);
        let next = browse(&granted, &["子目錄".into()]).unwrap();
        assert_eq!(next.entries[0].size_bytes, Some(3));
        for input in ["..", ".", "/etc", "子目錄/../外部", "外部", "子目錄/"] {
            assert!(browse(&granted, &[input.into()]).is_err(), "{input}");
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn comparison_preserves_origin_and_groups_only_identical_content() {
        let root = std::env::temp_dir().join(format!("pet-compare-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("子")).unwrap();
        for (path, contents) in [
            ("甲.TXT", b"abc"),
            ("子/甲.txt", b"abc"),
            ("乙.txt", b"xyz"),
            ("沒有副檔名", b"z00"),
        ] {
            fs::write(root.join(path), contents).unwrap();
        }
        symlink("/etc", root.join("外部")).unwrap();
        let granted =
            crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&root).unwrap();
        let result = compare(&granted, &[]).unwrap();
        assert_eq!(result.original.len(), 4);
        assert_eq!(result.organized.len(), 4);
        assert_eq!(result.duplicates.len(), 2);
        assert_eq!(
            result.duplicates[0].proposed[0],
            result.duplicates[1].proposed[0]
        );
        assert!(
            result
                .organized
                .iter()
                .any(|r| r.proposed == ["txt", "子", "甲.txt"])
        );
        assert!(
            result
                .organized
                .iter()
                .any(|r| r.proposed == ["無副檔名", "沒有副檔名"])
        );
        assert_eq!(result.skipped, 1);
        assert_eq!(compare(&granted, &["子".into()]).unwrap().original.len(), 1);
        assert!(compare(&granted, &["外部".into()]).is_err());
        assert_eq!(fs::read(root.join("乙.txt")).unwrap(), b"xyz");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn fil2001_integration_003_trash_file_preserves_content_and_origin() {
        let path = std::env::temp_dir().join(format!("pet-trash-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(path.join("來源")).unwrap();
        fs::write(path.join("來源/檔案.txt"), b"keep").unwrap();
        symlink("/etc/passwd", path.join("來源/連結")).unwrap();
        let root = crate::fil::fil2001::api_router::organizer::AuthorizedRoot::new(&path).unwrap();
        assert!(trash_file(&root, &["來源".into()], "連結").is_err());
        assert!(trash_file(&root, &["..".into()], "檔案.txt").is_err());
        assert!(trash_file(&root, &["來源".into()], "../檔案.txt").is_err());
        let receipt = trash_file(&root, &["來源".into()], "檔案.txt").unwrap();
        assert!(!path.join("來源/檔案.txt").exists());
        assert_eq!(
            fs::read(path.join(".pet-trash").join(&receipt).join("content")).unwrap(),
            b"keep"
        );
        let metadata =
            fs::read_to_string(path.join(".pet-trash").join(&receipt).join("origin.json")).unwrap();
        assert!(metadata.contains("來源"));
        assert!(metadata.contains("檔案.txt"));
        assert!(trash_file(&root, &["來源".into()], "檔案.txt").is_err());
        fs::remove_dir_all(path).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn fil2001_integration_004_restore_receipt_checks_bytes_and_never_overwrites() {
        let path = std::env::temp_dir().join(format!("pet-restore-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(path.join("來源")).unwrap();
        let target = path.join("來源/結果.txt");
        fs::write(&target, b"original").unwrap();
        let grant = AuthorizedRoot::new(&path).unwrap();
        let receipt = trash_file(&grant, &["來源".into()], "結果.txt").unwrap();
        let bucket = path.join(".pet-trash").join(&receipt);
        let prior = fs::read(bucket.join("origin.json")).unwrap();
        let plan = preview_restore(&grant, &receipt).unwrap();
        fs::write(&target, b"occupied").unwrap();
        assert!(confirm_restore(&grant, &plan).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"occupied");
        assert_eq!(fs::read(bucket.join("content")).unwrap(), b"original");
        fs::remove_file(&target).unwrap();
        fs::write(bucket.join("content"), b"replaced").unwrap();
        assert!(confirm_restore(&grant, &plan).is_err());
        assert!(!target.exists());
        assert!(preview_restore(&grant, "../escape").is_err());
        fs::write(bucket.join("content"), b"original").unwrap();
        let result = confirm_restore(&grant, &plan).unwrap();
        assert!(result.receipt_saved);
        assert!(
            bucket
                .join(format!("restore-{}.json", result.operation))
                .is_file()
        );
        assert_eq!(fs::read(&target).unwrap(), b"original");
        assert_eq!(fs::read(bucket.join("origin.json")).unwrap(), prior);
        assert!(confirm_restore(&grant, &plan).is_err());
        fs::remove_dir_all(&path).unwrap();
    }
}
