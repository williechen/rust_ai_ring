//! Linux 授權檔案的描述符操作。

use super::api_router::organizer::AuthorizedRoot;

/// 以授權根及逐層描述符開啟相對項目，不追蹤符號連結。
pub(super) fn open_relative(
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
