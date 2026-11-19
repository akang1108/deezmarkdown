use eframe::egui::{self, ScrollArea};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

/// Renders `markdown` read-only.
pub fn show(ui: &mut egui::Ui, cache: &mut CommonMarkCache, markdown: &str) {
    ScrollArea::vertical()
        .id_salt("preview_scroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            CommonMarkViewer::new().show(ui, cache, markdown);
        });
}
