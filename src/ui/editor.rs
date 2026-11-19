use eframe::egui::{self, ScrollArea, TextEdit, TextStyle};

/// Shows the raw markdown editor; returns true when the text changed this frame.
pub fn show(ui: &mut egui::Ui, text: &mut String) -> bool {
    let row_height = ui.text_style_height(&TextStyle::Monospace);
    // Pad the edit box to the pane height so clicking empty space below the text still focuses it.
    let min_rows = (ui.available_height() / row_height).floor().max(1.0) as usize;

    ScrollArea::vertical()
        .id_salt("editor_scroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(text)
                    .font(TextStyle::Monospace)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .desired_rows(min_rows)
                    .lock_focus(true),
            )
            .changed()
        })
        .inner
}
