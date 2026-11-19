mod app;
mod document;
mod markdown;
mod theme;
mod ui;

use std::path::PathBuf;

use app::DeezMarkdown;
use document::Document;
use eframe::egui;

fn main() -> eframe::Result {
    let initial = std::env::args_os().nth(1);
    if matches!(
        initial.as_deref().and_then(|a| a.to_str()),
        Some("-h" | "--help")
    ) {
        println!("usage: deezmarkdown [file.md]");
        return Ok(());
    }
    let initial = initial.map(PathBuf::from);

    let (doc, error) = match initial {
        Some(path) => match Document::open(&path) {
            Ok(doc) => (doc, None),
            Err(e) => (
                Document::default(),
                Some(format!("{}: {e}", path.display())),
            ),
        },
        None => (Document::default(), None),
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("deezmarkdown")
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([600.0, 360.0]),
        ..Default::default()
    };

    eframe::run_native(
        "deezmarkdown",
        options,
        Box::new(move |cc| Ok(Box::new(DeezMarkdown::new(cc, doc, error)))),
    )
}
