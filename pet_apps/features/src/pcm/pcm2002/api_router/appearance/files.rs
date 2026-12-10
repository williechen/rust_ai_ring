//! Linux 以固定目錄描述符逐層存取，拒絕符號連結與非一般檔案。
#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::{CStr, CString};
    use std::fs::File;
    use std::io::{self, Write};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Component, Path};
    use uuid::Uuid;

    fn path(bytes: &[u8]) -> io::Result<CString> {
        CString::new(bytes).map_err(|_| io::ErrorKind::InvalidInput.into())
    }
    fn status(code: i32) -> io::Result<()> {
        if code == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    fn at(dir: i32, p: &CStr, flags: i32, mode: libc::mode_t) -> io::Result<File> {
        // 成功開啟後將新描述符交給 File 持有。
        let fd = unsafe {
            libc::openat(
                dir,
                p.as_ptr(),
                flags | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
                mode,
            )
        };
        if fd < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(unsafe { File::from_raw_fd(fd) })
        }
    }
    fn dir(parent: &File, p: &CStr, create: bool) -> io::Result<File> {
        if create {
            match status(unsafe { libc::mkdirat(parent.as_raw_fd(), p.as_ptr(), 0o700) }) {
                Ok(()) => parent.sync_all()?,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        at(parent.as_raw_fd(), p, libc::O_RDONLY | libc::O_DIRECTORY, 0)
    }
    fn root(base: &Path, create: bool) -> io::Result<File> {
        if !base.is_absolute() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut current = at(libc::AT_FDCWD, c"/", libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
        for entry in base.components() {
            match entry {
                Component::RootDir => {}
                Component::Normal(name) => {
                    current = dir(&current, &path(name.as_bytes())?, create)?
                }
                _ => return Err(io::ErrorKind::InvalidInput.into()),
            }
        }
        dir(&current, c"pet-assets", create)
    }
    fn idle(root: &File, pet: Uuid, create: bool) -> io::Result<File> {
        dir(
            &dir(
                &dir(root, c"pets", create)?,
                &path(pet.to_string().as_bytes())?,
                create,
            )?,
            c"idle",
            create,
        )
    }
    fn asset(id: Uuid) -> io::Result<CString> {
        path(format!("{id}.png").as_bytes())
    }
    pub fn open(base: &Path, pet: Uuid, id: Uuid) -> io::Result<File> {
        let f = at(
            idle(&root(base, false)?, pet, false)?.as_raw_fd(),
            &asset(id)?,
            libc::O_RDONLY,
            0,
        )?;
        if !f.metadata()?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(f)
    }
    pub fn place(base: &Path, pet: Uuid, id: Uuid, bytes: &[u8]) -> io::Result<()> {
        let root = root(base, true)?;
        let stage = dir(&root, c"staging", true)?;
        let operation = path(id.to_string().as_bytes())?;
        let operation_dir = dir(&stage, &operation, true)?;
        let idle = idle(&root, pet, true)?;
        let final_name = asset(id)?;
        let tmp = path(format!("{}.png", Uuid::new_v4()).as_bytes())?;
        let result = (|| {
            let mut f = at(
                operation_dir.as_raw_fd(),
                &tmp,
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
                0o600,
            )?;
            f.write_all(bytes)?;
            f.sync_all()?;
            let linked = status(unsafe {
                libc::linkat(
                    operation_dir.as_raw_fd(),
                    tmp.as_ptr(),
                    idle.as_raw_fd(),
                    final_name.as_ptr(),
                    0,
                )
            });
            if let Err(e) = linked {
                if e.kind() != io::ErrorKind::AlreadyExists {
                    return Err(e);
                }
                // 回覆遺失後同一操作可重試，但不可覆寫既有檔案。
                let file = at(idle.as_raw_fd(), &final_name, libc::O_RDONLY, 0)?;
                if !file.metadata()?.is_file() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                use std::io::Read;
                let mut existing = Vec::new();
                file.take((bytes.len() + 1) as u64)
                    .read_to_end(&mut existing)?;
                if existing != bytes {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
            }
            idle.sync_all()
        })();
        // 只清理此操作剛建立的暫存項目。
        let _ = unsafe { libc::unlinkat(operation_dir.as_raw_fd(), tmp.as_ptr(), 0) };
        let _ =
            unsafe { libc::unlinkat(stage.as_raw_fd(), operation.as_ptr(), libc::AT_REMOVEDIR) };
        result
    }

    #[cfg(test)]
    #[test]
    fn pcm2002_unit_002_rejects_symlink_and_preserves_immutable_file() {
        let base = std::env::temp_dir().join(Uuid::new_v4().to_string());
        std::fs::create_dir(&base).unwrap();
        let (pet, op) = (Uuid::new_v4(), Uuid::new_v4());
        std::os::unix::fs::symlink(std::env::temp_dir(), base.join("pet-assets")).unwrap();
        assert!(place(&base, pet, op, b"test").is_err());
        std::fs::remove_file(base.join("pet-assets")).unwrap();
        place(&base, pet, op, b"test").unwrap();
        place(&base, pet, op, b"test").unwrap();
        assert!(place(&base, pet, op, b"changed").is_err());
        assert_eq!(open(&base, pet, op).unwrap().metadata().unwrap().len(), 4);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
use std::{fs::File, path::Path};
use uuid::Uuid;
pub fn open(root: &Path, pet: Uuid, id: Uuid) -> Result<File, String> {
    #[cfg(target_os = "linux")]
    {
        linux::open(root, pet, id).map_err(|_| "待機外觀檔案遺失或損毀".into())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (root, pet, id);
        Err("此平台尚未啟用待機換圖".into())
    }
}
pub fn place(root: &Path, pet: Uuid, id: Uuid, bytes: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::place(root, pet, id, bytes).map_err(|_| "無法儲存待機外觀檔案，舊外觀未變更".into())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (root, pet, id, bytes);
        Err("此平台尚未啟用待機換圖".into())
    }
}
