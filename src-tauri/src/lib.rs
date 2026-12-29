mod files;
mod launch;
mod menu;

use tauri::Emitter;

#[tauri::command]
fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(launch::PendingOpen::default())
        .invoke_handler(tauri::generate_handler![
            files::read_file,
            files::write_file,
            files::read_image,
            launch::launch_options,
            exit_app,
        ])
        .setup(|app| {
            app.set_menu(menu::build(app.handle())?)?;
            Ok(())
        })
        .on_menu_event(|app, event| menu::forward(app, event.id().as_ref()))
        .build(tauri::generate_context!())
        .expect("failed to build deezmarkdown")
        .run(|app, event| match event {
            // Dock Quit, logout and last-window-closed all land here; the frontend decides whether it is safe.
            // An explicit `exit_app` carries a code and passes through.
            tauri::RunEvent::ExitRequested { api, code, .. } if code.is_none() => {
                api.prevent_exit();
                let _ = app.emit("menu", "quit");
            }
            // Finder "Open With" on macOS arrives as an event, not as a CLI argument.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Opened { urls } => launch::forward_opened(app, &urls),
            _ => {}
        });
}
