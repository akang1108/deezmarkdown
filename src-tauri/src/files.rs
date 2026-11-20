use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

/// Reads a file as UTF-8; a missing path yields `None` so the caller can open an empty document bound to it.
#[tauri::command]
pub fn read_file(path: String) -> Result<Option<String>, String> {
    read(Path::new(&path)).map_err(|e| format!("{path}: {e}"))
}

#[tauri::command]
pub fn write_file(path: String, text: String) -> Result<(), String> {
    write(Path::new(&path), &text).map_err(|e| format!("{path}: {e}"))
}

fn read(path: &Path) -> std::io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Writes via a sibling temp file so a crash mid-save can't truncate the user's document.
/// Symlinks are followed so the link itself survives, and the original file mode is kept.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = target
        .file_name()
        .ok_or_else(|| std::io::Error::new(ErrorKind::InvalidInput, "not a file path"))?;
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(format!(".{}.deezmarkdown-tmp", std::process::id()));
    let tmp = target.with_file_name(tmp_name);

    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if let Ok(meta) = fs::metadata(&target) {
            fs::set_permissions(&tmp, meta.permissions())?;
        }
        fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("deezmarkdown-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn missing_file_reads_as_none() {
        let dir = temp_dir("missing");
        assert_eq!(read(&dir.join("nope.md")).unwrap(), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_then_read_round_trips_and_leaves_no_temp_file() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("a.md");
        write(&path, "# hi\n").unwrap();
        write(&path, "# hello\n").unwrap();
        assert_eq!(read(&path).unwrap().as_deref(), Some("# hello\n"));
        let leftovers = fs::read_dir(&dir).unwrap().count();
        assert_eq!(leftovers, 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn saving_through_a_symlink_keeps_the_link() {
        let dir = temp_dir("symlink");
        let real = dir.join("real.md");
        let link = dir.join("link.md");
        fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write(&link, "new").unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_utf8_is_an_error() {
        let dir = temp_dir("utf8");
        let path = dir.join("bin.md");
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert!(read(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_path_is_an_error_not_none() {
        let dir = temp_dir("dir");
        assert!(read(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
