use serde::Serialize;
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct LaunchOptions {
    pub path: Option<String>,
    pub vim: bool,
}

#[tauri::command]
pub fn launch_options() -> LaunchOptions {
    parse(std::env::args().skip(1))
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
            _ => options.path = Some(arg),
        }
    }
    options
}

#[cfg(target_os = "macos")]
pub fn forward_opened(app: &tauri::AppHandle, urls: &[tauri::Url]) {
    use tauri::Emitter;
    let Some(path) = urls
        .iter()
        .find_map(|url| url.to_file_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
    else {
        return;
    };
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
    fn ignores_unknown_flags() {
        assert_eq!(parse(args(&["-psn_0_1234"])).path, None);
    }
}
