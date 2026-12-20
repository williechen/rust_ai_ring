pub mod cleanup;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod text_preview;

#[cfg(all(test, target_os = "linux"))]
mod text_preview_tests {
    use crate::fil::fil2001::api_router::organizer::AuthorizedRoot;
    use std::{fs, os::unix::fs::symlink};

    /// 驗證唯讀預覽、容量限制與授權目錄的拒絕行為。
    #[test]
    fn fil2001_integration_006_reads_only_authorized_utf8_text() {
        let dir = std::env::temp_dir().join(format!("pet-preview-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join("文字.txt"),
            "繁體中文
",
        )
        .unwrap();
        fs::write(dir.join("二進位.txt"), [0xff, 0xfe]).unwrap();
        fs::write(dir.join("過大.txt"), vec![b'a'; 65_537]).unwrap();
        symlink("文字.txt", dir.join("連結.txt")).unwrap();
        let root = AuthorizedRoot::new(&dir).unwrap();
        let read = |name| super::text_preview::read(&root, &[], name);
        let text = read("文字.txt");
        let binary = read("二進位.txt");
        let oversized = read("過大.txt");
        let link = read("連結.txt");
        let invalid = read("../文字.txt");
        let unchanged = fs::read_to_string(dir.join("文字.txt")).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(
            text.unwrap(),
            "繁體中文
"
        );
        assert_eq!(
            unchanged,
            "繁體中文
"
        );
        assert!(binary.is_err());
        assert!(oversized.is_err());
        assert!(link.is_err());
        assert!(invalid.is_err());
    }
}
