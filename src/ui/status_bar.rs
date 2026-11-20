use eframe::egui::{self, RichText};

use crate::theme;

pub struct VimStatus<'a> {
    pub mode: &'a str,
    /// Search prompt being typed, or the last message from the engine.
    pub line: Option<String>,
    pub pending: String,
}

pub struct Status<'a> {
    pub file_name: &'a str,
    pub dirty: bool,
    pub words: usize,
    pub error: Option<&'a str>,
    pub vim: Option<VimStatus<'a>>,
}

pub fn show(ui: &mut egui::Ui, status: &Status) {
    ui.horizontal_centered(|ui| {
        if let Some(vim) = &status.vim {
            ui.label(
                RichText::new(format!(" {} ", vim.mode))
                    .strong()
                    .color(theme::background())
                    .background_color(theme::accent()),
            );
        }
        let marker = if status.dirty { " ●" } else { "" };
        ui.label(RichText::new(format!("{}{marker}", status.file_name)).strong());
        if let Some(line) = status.vim.as_ref().and_then(|vim| vim.line.as_deref()) {
            ui.label(RichText::new(line).monospace());
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("{} words", status.words)).weak());
            if let Some(vim) = &status.vim {
                ui.label(RichText::new(&vim.pending).monospace().weak());
            }
            if let Some(error) = status.error {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
        });
    });
}
