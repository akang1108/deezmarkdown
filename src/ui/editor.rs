use std::sync::Arc;

use eframe::egui::{
    self, Galley, Id, Pos2, Rect, ScrollArea, Shape, Stroke, TextBuffer, TextEdit, TextStyle,
    UiBuilder,
};

use crate::markdown;
use crate::theme;

use super::live_format;

const MAX_COLUMN_WIDTH: f32 = 780.0;
const BLOCK_PAD: f32 = 12.0;
/// Keeps the box clear of the cursor on the lines directly above and below it.
/// Fraction of the line height the caret covers.
const CARET_HEIGHT: f32 = 0.67;
const CARET_BLINK_SECS: f64 = 0.5;
const BLOCK_GAP: f32 = 3.0;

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
                // Reserved first so the block backgrounds paint beneath the text.
                let backgrounds = ui.painter().add(Shape::Noop);
                let output = TextEdit::multiline(text)
                    .id(id)
                    .layouter(&mut layouter)
                    .frame(egui::Frame::NONE)
                    .desired_width(width)
                    .desired_rows(min_rows)
                    .lock_focus(true)
                    .show(ui);
                let boxes = code_block_boxes(text, &output.galley, output.galley_pos, width);
                ui.painter().set(backgrounds, Shape::Vec(boxes));
                paint_caret(ui, &output, output.response.changed());
                output.response.changed()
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

/// One rounded box per code block, spanning every laid-out row of its lines (blank ones included).
fn code_block_boxes(text: &str, galley: &Galley, origin: Pos2, width: f32) -> Vec<Shape> {
    let blocks = markdown::code_block_lines(&markdown::runs(text));
    let mut line = 0;
    let mut spans: Vec<Option<(f32, f32)>> = vec![None; blocks.len()];

    for placed in &galley.rows {
        let rect = placed.rect();
        if let Some(i) = blocks.iter().position(|b| b.contains(&line)) {
            let (top, bottom) = spans[i].get_or_insert((rect.min.y, rect.max.y));
            *top = top.min(rect.min.y);
            *bottom = bottom.max(rect.max.y);
        }
        if placed.ends_with_newline {
            line += 1;
        }
    }

    spans
        .into_iter()
        .flatten()
        .map(|(top, bottom)| {
            let rect = Rect::from_min_max(
                Pos2::new(origin.x - BLOCK_PAD, origin.y + top + BLOCK_GAP),
                Pos2::new(origin.x + width + BLOCK_PAD, origin.y + bottom - BLOCK_GAP),
            );
            Shape::rect_filled(rect, 6.0, theme::code_background())
        })
        .collect()
}

/// Draws a caret shorter than the line, blinking but solid right after any input.
fn paint_caret(ui: &egui::Ui, output: &egui::text_edit::TextEditOutput, edited: bool) {
    let ctx = ui.ctx();
    if !output.response.has_focus() {
        return;
    }
    let Some(range) = output.cursor_range else {
        return;
    };

    let now = ctx.input(|i| i.time);
    let last_input_id = output.response.id.with("last_input");
    let active = edited || ctx.input(|i| !i.events.is_empty());
    let last_input = ctx.data_mut(|d| {
        let slot = d.get_temp_mut_or(last_input_id, now);
        if active {
            *slot = now;
        }
        *slot
    });

    let visible = (((now - last_input) / CARET_BLINK_SECS) as u64).is_multiple_of(2);
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(CARET_BLINK_SECS / 2.0));
    if !visible {
        return;
    }

    let row = output
        .galley
        .pos_from_cursor(range.primary)
        .translate(output.galley_pos.to_vec2());
    let shrink = row.height() * (1.0 - CARET_HEIGHT) / 2.0;
    let x = row.center().x;
    ui.painter().line_segment(
        [
            Pos2::new(x, row.min.y + shrink),
            Pos2::new(x, row.max.y - shrink),
        ],
        Stroke::new(2.0, theme::caret()),
    );
}
