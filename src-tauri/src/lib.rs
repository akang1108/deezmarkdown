mod files;
mod launch;
mod menu;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            files::read_file,
            files::write_file,
            launch::launch_options,
        ])
        .setup(|app| {
            app.set_menu(menu::build(app.handle())?)?;
            Ok(())
        })
        .on_menu_event(|app, event| menu::forward(app, event.id().as_ref()))
        .build(tauri::generate_context!())
        .expect("failed to build deezmarkdown")
        .run(|app, event| {
            // Finder "Open With" on macOS arrives as an event, not as a CLI argument.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = event {
                launch::forward_opened(app, &urls);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
