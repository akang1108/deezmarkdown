use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::State;
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct LaunchOptions {
    pub path: Option<String>,
    pub vim: bool,
}

/// A file Finder asked us to open before the webview was listening for events.
#[derive(Default)]
pub struct PendingOpen(Mutex<Option<String>>);

#[tauri::command]
pub fn launch_options(pending: State<PendingOpen>) -> LaunchOptions {
    let mut options = parse(std::env::args().skip(1));
    if let (Some(path), Ok(cwd)) = (&options.path, std::env::current_dir()) {
        options.path = Some(absolute(&cwd, path));
    }
    if options.path.is_none() {
        options.path = pending.0.lock().ok().and_then(|mut p| p.take());
    }
    options
}

/// Terminals and browsers hand out `file://` links for local documents.
fn from_file_url(arg: &str) -> Option<String> {
    let url = tauri::Url::parse(arg)
        .ok()
        .filter(|u| u.scheme() == "file")?;
    Some(url.to_file_path().ok()?.to_string_lossy().into_owned())
}

/// Relative links and images are resolved from the document's path, which needs it to be absolute.
fn absolute(base: &Path, path: &str) -> String {
    let mut out = PathBuf::new();
    for part in base.join(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out.to_string_lossy().into_owned()
}

fn parse(args: impl Iterator<Item = String>) -> LaunchOptions {
    let mut options = LaunchOptions {
        path: None,
        vim: true,
    };
    for arg in args {
        match arg.as_str() {
            "--no-vim" => options.vim = false,
            // Launchers like macOS Gatekeeper pass `-psn_...` and tauri dev passes its own flags.
            other if other.starts_with('-') => {}
            _ => options.path = Some(from_file_url(&arg).unwrap_or(arg)),
        }
    }
    options
}

#[cfg(target_os = "macos")]
pub fn forward_opened(app: &tauri::AppHandle, urls: &[tauri::Url]) {
    use tauri::{Emitter, Manager};
    let Some(path) = urls
        .iter()
        .find_map(|url| url.to_file_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
    else {
        return;
    };
    // Cold launch: the frontend asks for this in `launch_options`. Warm launch: it is listening for the event.
    if let Ok(mut pending) = app.state::<PendingOpen>().0.lock() {
        *pending = Some(path.clone());
    }
    let _ = app.emit("open-path", path);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn defaults_to_vim_and_no_path() {
        assert_eq!(
            parse(args(&[])),
            LaunchOptions {
                path: None,
                vim: true
            }
        );
    }

    #[test]
    fn reads_path_and_no_vim_flag_in_any_order() {
        let a = parse(args(&["--no-vim", "n.md"]));
        let b = parse(args(&["n.md", "--no-vim"]));
        assert_eq!(a, b);
        assert_eq!(a.path.as_deref(), Some("n.md"));
        assert!(!a.vim);
    }

    #[test]
    fn last_path_wins_and_spaces_survive() {
        assert_eq!(
            parse(args(&["a.md", "my notes.md"])).path.as_deref(),
            Some("my notes.md")
        );
    }

    #[cfg(unix)]
    #[test]
    fn launch_paths_become_absolute_without_dot_segments() {
        let base = Path::new("/home/me/docs");
        assert_eq!(absolute(base, "n.md"), "/home/me/docs/n.md");
        assert_eq!(absolute(base, "./../other/n.md"), "/home/me/other/n.md");
        assert_eq!(absolute(base, "/tmp/n.md"), "/tmp/n.md");
    }

    #[cfg(unix)]
    #[test]
    fn file_urls_are_read_as_paths() {
        let path = |arg| parse(args(&[arg])).path.unwrap();
        assert_eq!(path("file:///tmp/n.md"), "/tmp/n.md");
        assert_eq!(path("file:///tmp/my%20notes.md"), "/tmp/my notes.md");
        assert_eq!(path("file://localhost/tmp/n.md"), "/tmp/n.md");
        // Only URLs are decoded: a plain file may really have these characters in its name.
        assert_eq!(path("100%20.md"), "100%20.md");
    }

    #[test]
    fn ignores_unknown_flags() {
        assert_eq!(parse(args(&["-psn_0_1234"])).path, None);
    }
}
