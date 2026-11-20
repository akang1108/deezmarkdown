mod app;
mod document;
mod markdown;
mod screenshot;
mod search;
mod table;
mod theme;
mod ui;
mod vim;

use std::path::PathBuf;

use app::DeezMarkdown;
use document::Document;
use eframe::egui;

fn main() -> eframe::Result {
    let mut initial = None;
    let mut vim = true;
    let mut shot = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => {
                println!("usage: deezmarkdown [--no-vim] [--screenshot out.png] [file.md]");
                return Ok(());
            }
            Some("--no-vim") => vim = false,
            Some("--screenshot") => shot = args.next().map(PathBuf::from),
            _ => initial = Some(PathBuf::from(arg)),
        }
    }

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
        Box::new(move |cc| Ok(Box::new(DeezMarkdown::new(cc, doc, error, vim, shot)))),
    )
}
