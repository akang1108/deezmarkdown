use std::sync::Arc;

use eframe::egui::{self, Id, ScrollArea, TextBuffer, TextEdit, TextStyle, UiBuilder};

use super::live_format;

const MAX_COLUMN_WIDTH: f32 = 780.0;

/// Single-pane live markdown editor; returns true when the text changed this frame.
///
/// `generation` changes per loaded file so egui drops undo history and scroll offset.
pub fn show(ui: &mut egui::Ui, text: &mut String, generation: u64) -> bool {
    let id = Id::new(("editor", generation));
    let ctx = ui.ctx().clone();

    let cursor_of = |ctx: &egui::Context| {
        TextEdit::load_state(ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map(|r| (r.primary.index.0, r.secondary.index.0))
    };
    let active = live_format::active_lines(text, cursor_of(&ctx));

    let row_height = ui.text_style_height(&TextStyle::Body);
    // Pad the edit box to the pane height so clicking empty space below the text still focuses it.
    let min_rows = (ui.available_height() / row_height).ceil().max(1.0) as usize;

    let mut layouter =
        |ui: &egui::Ui, buf: &dyn TextBuffer, wrap_width: f32| -> Arc<egui::Galley> {
            let job = live_format::layout_job(buf.as_str(), &active, wrap_width);
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };

    let changed = ScrollArea::vertical()
        .id_salt(("editor_scroll", generation))
        .auto_shrink(false)
        .show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            let width = full.width().min(MAX_COLUMN_WIDTH);
            let column = egui::Rect::from_center_size(
                full.center_top() + egui::vec2(0.0, full.height() / 2.0),
                egui::vec2(width, full.height()),
            );
            ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
                ui.add(
                    TextEdit::multiline(text)
                        .id(id)
                        .layouter(&mut layouter)
                        .frame(egui::Frame::NONE)
                        .desired_width(width)
                        .desired_rows(min_rows)
                        .lock_focus(true),
                )
                .changed()
            })
            .inner
        })
        .inner;

    // The cursor moving between lines changes which syntax is revealed, so repaint to pick it up.
    if live_format::active_lines(text, cursor_of(&ctx)) != active {
        ctx.request_repaint();
    }
    changed
}
