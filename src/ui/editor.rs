use std::ops::RangeInclusive;
use std::sync::Arc;

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{
    self, Event, FontId, Galley, Id, Key, Modifiers, Pos2, Rect, ScrollArea, Shape, Stroke,
    StrokeKind, TextBuffer, TextEdit, TextStyle, UiBuilder,
};

use crate::markdown;
use crate::search::Query;
use crate::table;
use crate::theme;
use crate::vim::{Input, Mode, Vim};

use super::live_format;

const MAX_COLUMN_WIDTH: f32 = 780.0;
const BLOCK_PAD: f32 = 12.0;
/// Keeps the box clear of the cursor on the lines directly above and below it.
/// Fraction of the line height the caret covers.
const CARET_HEIGHT: f32 = 0.67;
const CARET_BLINK_SECS: f64 = 0.5;
const BLOCK_GAP: f32 = 3.0;
const QUOTE_BAR_WIDTH: f32 = 3.0;
const QUOTE_BAR_OFFSET: f32 = 14.0;
/// Body line height as laid out by `live_format`; only used to size half-page jumps.
const ROW_HEIGHT_ESTIMATE: f32 = 26.0;
const BLOCK_CARET_FALLBACK_WIDTH: f32 = 8.0;
/// Bounds highlight work in documents with a huge number of matches.
const MAX_HIGHLIGHTS: usize = 2000;

/// What the painter needs from the vim engine after this frame's input was applied.
struct VimView {
    mode: Mode,
    cursor: usize,
    moved: bool,
    query: Option<Query>,
}

/// Single-pane live markdown editor; returns true when the text changed this frame.
///
/// `generation` changes per loaded file so egui drops undo history and scroll offset.
pub fn show(ui: &mut egui::Ui, text: &mut String, generation: u64, vim: Option<&mut Vim>) -> bool {
    let id = Id::new(("editor", generation));
    let ctx = ui.ctx().clone();

    let cursor_of = |ctx: &egui::Context| {
        TextEdit::load_state(ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map(|r| (r.primary.index.0, r.secondary.index.0))
    };
    let page = (ui.available_height() / ROW_HEIGHT_ESTIMATE) as usize;
    // Before vim, so its cursor is adopted from the remapped one in the same frame.
    let mut vim_changed = align_idle_tables(&ctx, id, text);
    let view = vim.map(|vim| {
        let mut vim_edited = false;
        let moved = drive_vim(ui, &ctx, id, vim, text, page, &mut vim_edited);
        vim_changed |= vim_edited;
        VimView {
            mode: vim.mode(),
            cursor: vim.cursor(),
            moved,
            query: vim.highlight(),
        }
    });

    // Computed after vim has moved the cursor so the right line's syntax is revealed this frame.
    let tables = tables_in(text);
    let active = active_range(text, cursor_of(&ctx), &tables);

    let row_height = ui.text_style_height(&TextStyle::Body);
    // Pad the edit box to the pane height so clicking empty space below the text still focuses it.
    let min_rows = (ui.available_height() / row_height).ceil().max(1.0) as usize;

    let mut layouter =
        |ui: &egui::Ui, buf: &dyn TextBuffer, wrap_width: f32| -> Arc<egui::Galley> {
            ui.fonts_mut(|fonts| {
                let advance = fonts.glyph_width(&FontId::monospace(theme::CODE_SIZE), ' ');
                let job = live_format::layout_job(buf.as_str(), &active, wrap_width, advance);
                fonts.layout_job(job)
            })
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
                let mut boxes = code_block_boxes(text, &output.galley, output.galley_pos, width);
                boxes.extend(quote_bars(text, &output.galley, output.galley_pos));
                boxes.extend(table_boxes(
                    text,
                    &tables,
                    &active,
                    &output.galley,
                    output.galley_pos,
                ));
                let modal = view.as_ref().filter(|v| v.mode != Mode::Insert);
                if let Some(query) = view.as_ref().and_then(|v| v.query.as_ref()) {
                    boxes.extend(match_boxes(text, query, &output.galley, output.galley_pos));
                }
                ui.painter().set(backgrounds, Shape::Vec(boxes));
                match modal {
                    Some(v) => {
                        let block = block_caret(&output.galley, output.galley_pos, v.cursor);
                        if v.moved {
                            ui.scroll_to_rect(block, None);
                        }
                        if output.response.has_focus() {
                            ui.painter().rect_filled(
                                block,
                                2.0,
                                theme::caret().gamma_multiply(0.6),
                            );
                        }
                    }
                    None => paint_caret(ui, &output, output.response.changed()),
                }
                output.response.changed()
            })
            .inner
        })
        .inner;
    let changed = changed || vim_changed;

    // The cursor moving between lines changes which syntax is revealed, so repaint to pick it up.
    if active_range(text, cursor_of(&ctx), &tables_in(text)) != active {
        ctx.request_repaint();
    }
    changed
}

fn tables_in(text: &str) -> Vec<RangeInclusive<usize>> {
    if !text.contains('|') {
        return Vec::new();
    }
    markdown::table_lines(&markdown::runs(text))
}

/// Lines whose syntax stays visible: those under the cursor, widened to whole tables.
fn active_range(
    text: &str,
    cursor: Option<(usize, usize)>,
    tables: &[RangeInclusive<usize>],
) -> RangeInclusive<usize> {
    live_format::expand_to_tables(live_format::active_lines(text, cursor), tables)
}

/// Aligns tables the cursor has left, keeping the cursor on the same text; true if anything changed.
fn align_idle_tables(ctx: &egui::Context, id: Id, text: &mut String) -> bool {
    let tables = tables_in(text);
    if tables.is_empty() {
        return false;
    }
    let state = TextEdit::load_state(ctx, id);
    let range = state.as_ref().and_then(|s| s.cursor.char_range());
    let cursor = range.map(|r| (r.primary.index.0, r.secondary.index.0));
    let keep = active_range(text, cursor, &tables);
    let Some(aligned) = table::reformat(text, &tables, &keep) else {
        return false;
    };
    if let (Some(mut state), Some(range)) = (state, range) {
        state.cursor.set_char_range(Some(CCursorRange {
            primary: CCursor::new(aligned.remap(range.primary.index.0)),
            secondary: CCursor::new(aligned.remap(range.secondary.index.0)),
            h_pos: None,
        }));
        state.store(ctx, id);
    }
    *text = aligned.text;
    true
}

/// Feeds this frame's keys to the vim engine and writes its cursor back; returns true if it moved it.
fn drive_vim(
    ui: &egui::Ui,
    ctx: &egui::Context,
    id: Id,
    vim: &mut Vim,
    text: &mut String,
    page: usize,
    changed: &mut bool,
) -> bool {
    // Keys need a home from the first frame, without clicking into the editor first.
    if ui.is_enabled() && ctx.memory(|m| m.focused().is_none()) {
        ctx.memory_mut(|m| m.request_focus(id));
    }
    if !ui.is_enabled() || !ctx.memory(|m| m.has_focus(id)) {
        return false;
    }

    let inputs = take_inputs(ctx, vim.mode());
    let state = TextEdit::load_state(ctx, id);
    let current = state
        .as_ref()
        .and_then(|s| s.cursor.char_range())
        .map_or((0, 0), |r| (r.primary.index.0, r.secondary.index.0));

    let outcome = vim.process(text, current, &inputs, page);
    *changed = outcome.changed;
    let Some((primary, secondary)) = outcome.selection else {
        return false;
    };
    let mut state = state.unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange {
        primary: CCursor::new(primary),
        secondary: CCursor::new(secondary),
        h_pos: None,
    }));
    state.store(ctx, id);
    true
}

enum Keyed {
    Pass,
    Swallow,
    Input(Input),
}

/// Removes the events vim handles so the text widget doesn't also act on them.
fn take_inputs(ctx: &egui::Context, mode: Mode) -> Vec<Input> {
    let modal = mode != Mode::Insert;
    ctx.input_mut(|i| {
        let mut inputs = Vec::new();
        i.events.retain(|event| match event {
            Event::Text(typed) if modal => {
                inputs.extend(typed.chars().filter(|c| !c.is_control()).map(Input::Char));
                false
            }
            Event::Key {
                key,
                pressed,
                modifiers,
                ..
            } => match classify_key(*key, *modifiers, modal) {
                Keyed::Pass => true,
                Keyed::Swallow => false,
                Keyed::Input(input) => {
                    if *pressed {
                        inputs.push(input);
                    }
                    false
                }
            },
            _ => true,
        });
        inputs
    })
}

fn classify_key(key: Key, modifiers: Modifiers, modal: bool) -> Keyed {
    if modifiers.ctrl {
        // Ctrl+S and friends stay with the app's own shortcuts.
        return match key {
            Key::OpenBracket => Keyed::Input(Input::Esc),
            Key::R | Key::D | Key::U | Key::F | Key::B if modal => {
                let letter = key.name().to_ascii_lowercase().chars().next();
                letter.map_or(Keyed::Pass, |c| Keyed::Input(Input::Ctrl(c)))
            }
            _ => Keyed::Pass,
        };
    }
    if modifiers.command || modifiers.alt {
        return Keyed::Pass;
    }
    match key {
        Key::Escape => Keyed::Input(Input::Esc),
        _ if !modal => Keyed::Pass,
        Key::Enter => Keyed::Input(Input::Enter),
        Key::Backspace => Keyed::Input(Input::Backspace),
        Key::ArrowLeft => Keyed::Input(Input::Left),
        Key::ArrowRight => Keyed::Input(Input::Right),
        Key::ArrowUp => Keyed::Input(Input::Up),
        Key::ArrowDown => Keyed::Input(Input::Down),
        // Typed characters arrive as Text events; the matching key events would otherwise reach the widget.
        _ => Keyed::Swallow,
    }
}

/// Rect of the character under the cursor, as wide as the glyph when it sits on one row.
fn block_caret(galley: &Galley, origin: Pos2, index: usize) -> Rect {
    let here = galley.pos_from_cursor(CCursor::new(index));
    let next = galley.pos_from_cursor(CCursor::new(index + 1));
    let same_row = (here.min.y - next.min.y).abs() < 1.0;
    let width = if same_row && next.min.x > here.min.x {
        next.min.x - here.min.x
    } else {
        BLOCK_CARET_FALLBACK_WIDTH
    };
    let shrink = here.height() * (1.0 - CARET_HEIGHT) / 2.0;
    Rect::from_min_max(
        Pos2::new(here.min.x, here.min.y + shrink),
        Pos2::new(here.min.x + width, here.max.y - shrink),
    )
    .translate(origin.to_vec2())
}

fn match_boxes(text: &str, query: &Query, galley: &Galley, origin: Pos2) -> Vec<Shape> {
    let chars: Vec<char> = text.chars().collect();
    query
        .find_all(&chars, MAX_HIGHLIGHTS)
        .into_iter()
        .map(|start| {
            let from = galley.pos_from_cursor(CCursor::new(start));
            let to = galley.pos_from_cursor(CCursor::new(start + query.width()));
            let same_row = (from.min.y - to.min.y).abs() < 1.0;
            let right = if same_row {
                to.min.x
            } else {
                galley.rect.max.x
            };
            let rect = Rect::from_min_max(
                Pos2::new(from.min.x, from.min.y),
                Pos2::new(right, from.max.y),
            )
            .translate(origin.to_vec2());
            Shape::rect_filled(rect, 2.0, theme::search_match())
        })
        .collect()
}

/// A grid per table: outer border, column lines through the pipes, and rules between rows.
///
/// Column lines are skipped for a table whose rows wrapped, since the pipes then don't line up.
fn table_boxes(
    text: &str,
    tables: &[RangeInclusive<usize>],
    active: &RangeInclusive<usize>,
    galley: &Galley,
    origin: Pos2,
) -> Vec<Shape> {
    // (top, bottom, right) of each logical line, wrapped rows merged, plus how many rows it took.
    let mut spans: Vec<(f32, f32, f32, usize)> = Vec::new();
    let mut continuing = false;
    for placed in &galley.rows {
        let rect = placed.rect();
        match spans.last_mut() {
            Some(span) if continuing => {
                span.0 = span.0.min(rect.min.y);
                span.1 = span.1.max(rect.max.y);
                span.2 = span.2.max(rect.max.x);
                span.3 += 1;
            }
            _ => spans.push((rect.min.y, rect.max.y, rect.max.x, 1)),
        }
        continuing = !placed.ends_with_newline;
    }

    let source_lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut line_starts = Vec::with_capacity(source_lines.len());
    let mut chars = 0;
    for line in &source_lines {
        line_starts.push(chars);
        chars += line.chars().count();
    }
    let line_color = Stroke::new(1.0, theme::border());
    let shift = live_format::TABLE_GRID_SHIFT;
    let mut shapes = Vec::new();
    for table in tables {
        let (first, last) = (*table.start(), *table.end());
        if last >= spans.len() || last <= first {
            continue;
        }
        let rendered = !active.contains(&first);
        let wrapped = spans[first..=last].iter().any(|s| s.3 > 1);
        let pipes = source_lines
            .get(first)
            .map(|line| pipe_columns(line, line_starts[first], galley, origin))
            .unwrap_or_default();

        // Outer pipes sit at the grid's edges when rendered; otherwise fall back to a padded box.
        let (left, right) = match (rendered && !wrapped, pipes.first(), pipes.last()) {
            (true, Some(&l), Some(&r)) if pipes.len() >= 2 => (l, r),
            _ => {
                let widest = spans[first..=last].iter().map(|s| s.2).fold(0.0, f32::max);
                (origin.x - BLOCK_PAD, origin.x + widest + BLOCK_PAD)
            }
        };
        let rect = Rect::from_min_max(
            Pos2::new(left, origin.y + spans[first].0 - shift),
            Pos2::new(right, origin.y + spans[last].1 - shift),
        );
        shapes.push(Shape::rect_filled(rect, 3.0, theme::code_background()));
        shapes.push(Shape::rect_stroke(
            rect,
            3.0,
            line_color,
            StrokeKind::Inside,
        ));

        if !rendered {
            continue;
        }
        let mut horizontal = |y: f32| {
            let y = y - shift;
            shapes.push(Shape::line_segment(
                [Pos2::new(rect.min.x, y), Pos2::new(rect.max.x, y)],
                line_color,
            ));
        };
        // The collapsed delimiter row becomes the line under the header.
        horizontal(origin.y + (spans[first + 1].0 + spans[first + 1].1) / 2.0);
        for span in spans.get(first + 2..last).unwrap_or_default() {
            horizontal(origin.y + span.1);
        }
        if !wrapped && pipes.len() > 2 {
            for &x in &pipes[1..pipes.len() - 1] {
                shapes.push(Shape::line_segment(
                    [Pos2::new(x, rect.min.y), Pos2::new(x, rect.max.y)],
                    line_color,
                ));
            }
        }
    }
    shapes
}

/// Screen x of the middle of each unescaped pipe on the table's header line.
fn pipe_columns(line: &str, line_start: usize, galley: &Galley, origin: Pos2) -> Vec<f32> {
    let mut columns = Vec::new();
    let mut escaped = false;
    for (i, c) in line.chars().enumerate() {
        if c == '|' && !escaped {
            let here = galley.pos_from_cursor(CCursor::new(line_start + i));
            let next = galley.pos_from_cursor(CCursor::new(line_start + i + 1));
            let width = if (here.min.y - next.min.y).abs() < 1.0 {
                next.min.x - here.min.x
            } else {
                0.0
            };
            columns.push(origin.x + here.min.x + width / 2.0);
        }
        escaped = c == '\\' && !escaped;
    }
    columns
}

/// Vertical extent of each block, spanning every laid-out row of its lines (blank ones included).
fn block_spans(blocks: &[RangeInclusive<usize>], galley: &Galley) -> Vec<(f32, f32)> {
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
    spans.into_iter().flatten().collect()
}

/// One rounded box per code block.
fn code_block_boxes(text: &str, galley: &Galley, origin: Pos2, width: f32) -> Vec<Shape> {
    let blocks = markdown::code_block_lines(&markdown::runs(text));
    block_spans(&blocks, galley)
        .into_iter()
        .map(|(top, bottom)| {
            let rect = Rect::from_min_max(
                Pos2::new(origin.x - BLOCK_PAD, origin.y + top + BLOCK_GAP),
                Pos2::new(origin.x + width + BLOCK_PAD, origin.y + bottom - BLOCK_GAP),
            );
            Shape::rect_filled(rect, 6.0, theme::code_background())
        })
        .collect()
}

/// An accent bar beside each blockquote; its `> ` prefix is hidden off the cursor line.
fn quote_bars(text: &str, galley: &Galley, origin: Pos2) -> Vec<Shape> {
    let blocks = markdown::quote_lines(&markdown::runs(text));
    block_spans(&blocks, galley)
        .into_iter()
        .map(|(top, bottom)| {
            let x = origin.x - QUOTE_BAR_OFFSET;
            let rect = Rect::from_min_max(
                Pos2::new(x, origin.y + top + BLOCK_GAP),
                Pos2::new(x + QUOTE_BAR_WIDTH, origin.y + bottom - BLOCK_GAP),
            );
            Shape::rect_filled(rect, 2.0, theme::accent().gamma_multiply(0.5))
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
