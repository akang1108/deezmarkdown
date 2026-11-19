use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Writes via a sibling temp file + rename so a crash mid-write can't truncate the original.
fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".deezmarkdown.tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

/// The markdown text being edited plus its backing file, if any.
#[derive(Default)]
pub struct Document {
    path: Option<PathBuf>,
    pub text: String,
    dirty: bool,
}

impl Document {
    /// Loads `path`, or starts an empty document bound to it when the file doesn't exist yet.
    pub fn open(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            path: Some(path.to_path_buf()),
            text,
            dirty: false,
        })
    }

    #[cfg(test)]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn discard_dirty(&mut self) {
        self.dirty = false;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn file_name(&self) -> String {
        self.path
            .as_deref()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "untitled.md".to_owned())
    }

    /// Writes to the current path; returns `Ok(false)` when there is no path yet.
    pub fn save(&mut self) -> io::Result<bool> {
        let Some(path) = &self.path else {
            return Ok(false);
        };
        write_atomic(path, &self.text)?;
        self.dirty = false;
        Ok(true)
    }

    pub fn save_as(&mut self, path: PathBuf) -> io::Result<()> {
        write_atomic(&path, &self.text)?;
        self.path = Some(path);
        self.dirty = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "deezmarkdown-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn open_missing_file_yields_empty_clean_document_bound_to_path() {
        let path = temp_dir().join("missing.md");
        let _ = fs::remove_file(&path);
        let doc = Document::open(&path).unwrap();
        assert_eq!(doc.text, "");
        assert!(!doc.is_dirty());
        assert_eq!(doc.path(), Some(path.as_path()));
    }

    #[test]
    fn save_writes_text_and_clears_dirty_flag() {
        let path = temp_dir().join("save.md");
        let mut doc = Document::open(&path).unwrap();
        doc.text = "# hi".into();
        doc.mark_dirty();
        assert!(doc.save().unwrap());
        assert!(!doc.is_dirty());
        assert_eq!(fs::read_to_string(&path).unwrap(), "# hi");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn save_without_path_reports_false() {
        let mut doc = Document::default();
        assert!(!doc.save().unwrap());
    }

    #[test]
    fn save_as_binds_path() {
        let path = temp_dir().join("as.md");
        let mut doc = Document {
            text: "x".into(),
            ..Default::default()
        };
        doc.save_as(path.clone()).unwrap();
        assert_eq!(doc.path(), Some(path.as_path()));
        assert_eq!(doc.file_name(), "as.md");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn unnamed_document_has_default_name() {
        assert_eq!(Document::default().file_name(), "untitled.md");
    }
}
