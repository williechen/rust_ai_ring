use crate::fil::fil2001::api_router::organizer::AuthorizedRoot;

/// 從授權根唯讀預覽最多 64 KiB 的 UTF-8 一般檔案。
#[cfg(target_os = "linux")]
pub(crate) fn read(
    root: &AuthorizedRoot,
    directory: &[String],
    name: &str,
) -> Result<String, String> {
    use crate::fil::fil2001::filesystem::open_relative;
    use std::io::Read;

    const MAX_BYTES: u64 = 64 * 1024;
    if directory.first().is_some_and(|part| part == ".pet-trash") || name == ".pet-trash" {
        return Err("無法預覽垃圾桶項目".into());
    }
    let mut path = directory.to_vec();
    path.push(name.to_owned());
    let file = open_relative(root, &path, false)?;
    let metadata = file.metadata().map_err(|_| "無法讀取檔案資訊")?;
    if !metadata.is_file() {
        return Err("只能預覽一般檔案".into());
    }
    if metadata.len() > MAX_BYTES {
        return Err("文字預覽上限為 64 KiB".into());
    }

    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "無法讀取檔案內容")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("文字預覽上限為 64 KiB".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "只能預覽 UTF-8 文字檔")?;
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
    {
        return Err("只能預覽 UTF-8 文字檔".into());
    }
    Ok(text)
}

/// 非 Linux 平台先回報無法預覽。
#[cfg(not(target_os = "linux"))]
pub(crate) fn read(_: &AuthorizedRoot, _: &[String], _: &str) -> Result<String, String> {
    Err("這個平台目前無法預覽授權文字檔".into())
}
