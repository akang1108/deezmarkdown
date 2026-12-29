use tauri::menu::{Menu, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Wry};

/// Menu ids double as the event payload the frontend listens for.
const OPEN: &str = "open";
const SAVE: &str = "save";
const SAVE_AS: &str = "save-as";
const TOGGLE_VIM: &str = "toggle-vim";
const QUIT: &str = "quit";
const TOGGLE_OUTLINE: &str = "toggle-outline";
const ZOOM_IN: &str = "zoom-in";
const ZOOM_OUT: &str = "zoom-out";
const ZOOM_RESET: &str = "zoom-reset";

/// Undo/redo are deliberately absent: a native Edit-menu undo would bypass the editor's own history.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    // Plain Ctrl+O is vim's jump-back, so outside macOS Open takes Ctrl+Shift+O.
    let open_accelerator = if cfg!(target_os = "macos") {
        "Cmd+O"
    } else {
        "Ctrl+Shift+O"
    };
    let open = MenuItemBuilder::with_id(OPEN, "Open…")
        .accelerator(open_accelerator)
        .build(app)?;
    let save = MenuItemBuilder::with_id(SAVE, "Save")
        .accelerator("CmdOrCtrl+S")
        .build(app)?;
    let save_as = MenuItemBuilder::with_id(SAVE_AS, "Save As…")
        .accelerator("CmdOrCtrl+Shift+S")
        .build(app)?;
    let toggle_vim = MenuItemBuilder::with_id(TOGGLE_VIM, "Toggle Vim Mode")
        .accelerator("CmdOrCtrl+Alt+V")
        .build(app)?;

    let file = SubmenuBuilder::new(app, "File")
        .items(&[&open, &save, &save_as])
        .separator()
        .item(&PredefinedMenuItem::close_window(app, None)?)
        .build()?;
    let item = |id: &str, label: &str, accelerator: &str| {
        MenuItemBuilder::with_id(id, label)
            .accelerator(accelerator)
            .build(app)
    };
    let view = SubmenuBuilder::new(app, "View")
        .item(&item(TOGGLE_OUTLINE, "Toggle Outline", "CmdOrCtrl+Alt+O")?)
        .item(&toggle_vim)
        .separator()
        .item(&item(ZOOM_IN, "Zoom In", "CmdOrCtrl+=")?)
        .item(&item(ZOOM_OUT, "Zoom Out", "CmdOrCtrl+-")?)
        .item(&item(ZOOM_RESET, "Actual Size", "CmdOrCtrl+0")?)
        .build()?;

    let menu = Menu::new(app)?;
    #[cfg(target_os = "macos")]
    {
        let name = app.package_info().name.clone();
        // A native quit would skip the frontend's unsaved-changes prompt, so Quit goes through the same path as closing.
        let quit = MenuItemBuilder::with_id(QUIT, "Quit")
            .accelerator("CmdOrCtrl+Q")
            .build(app)?;
        let app_menu = SubmenuBuilder::new(app, name)
            .about(None)
            .separator()
            .hide()
            .hide_others()
            .show_all()
            .separator()
            .item(&quit)
            .build()?;
        menu.append(&app_menu)?;
    }
    menu.append(&file)?;
    // macOS needs an Edit menu for Cmd+C/V to work; elsewhere its accelerators would shadow vim's Ctrl-A/X/V.
    #[cfg(target_os = "macos")]
    menu.append(
        &SubmenuBuilder::new(app, "Edit")
            .cut()
            .copy()
            .paste()
            .select_all()
            .build()?,
    )?;
    menu.append(&view)?;
    Ok(menu)
}

pub fn forward(app: &AppHandle, id: &str) {
    if matches!(
        id,
        OPEN | SAVE
            | SAVE_AS
            | TOGGLE_VIM
            | TOGGLE_OUTLINE
            | ZOOM_IN
            | ZOOM_OUT
            | ZOOM_RESET
            | QUIT
    ) {
        let _ = app.emit("menu", id);
    }
}
