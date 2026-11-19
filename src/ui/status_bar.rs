use eframe::egui::{self, RichText};

pub struct Status<'a> {
    pub file_name: &'a str,
    pub dirty: bool,
    pub words: usize,
    pub error: Option<&'a str>,
}

pub fn show(ui: &mut egui::Ui, status: &Status) {
    ui.horizontal_centered(|ui| {
        let marker = if status.dirty { " ●" } else { "" };
        ui.label(RichText::new(format!("{}{marker}", status.file_name)).strong());

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("{} words", status.words)).weak());
            if let Some(error) = status.error {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
        });
    });
}
