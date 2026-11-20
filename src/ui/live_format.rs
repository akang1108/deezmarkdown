//! Turns markdown runs into a styled egui layout so the editor renders as you type.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontFamily, FontId, Stroke};
use unicode_width::UnicodeWidthStr;

use crate::markdown::{self, Flags};
use crate::theme;

/// Syntax shrinks to this size (and goes transparent) instead of being removed, so cursor math stays valid.
const FENCE_PADDING: f32 = 10.0;
const HIDDEN_SIZE: f32 = 1.0;
const TABLE_LINE_FACTOR: f32 = 2.0;
/// Rendered height of monospace glyphs relative to the font size.
const GLYPH_FACTOR: f32 = 1.15;

/// Egui top-aligns text in a tall row, so table grid lines move up by this to centre the text.
pub const TABLE_GRID_SHIFT: f32 = theme::CODE_SIZE * (TABLE_LINE_FACTOR - GLYPH_FACTOR) / 2.0;

/// `mono_advance` is the monospace glyph width, used to tell which tables fit without wrapping.
pub fn layout_job(
    text: &str,
    active: &RangeInclusive<usize>,
    wrap_width: f32,
    mono_advance: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let runs = markdown::runs(text);
    let gridded = gridded_lines(text, &runs, wrap_width, mono_advance);
    for run in runs {
        let on_active_line = active.contains(&run.line);
        // Table cells keep their inline syntax visible: hiding it would break the column alignment.
        let syntax = (run.flags.marker && !run.flags.table) || run.flags.fence;
        let hidden = (syntax || run.flags.table_rule) && !on_active_line;
        // The editor paints continuous column lines over a table's pipes, so the glyphs go invisible.
        let grid_pipe = run.flags.table_pipe && !on_active_line && gridded.contains(&run.line);
        job.append(
            &text[run.range.clone()],
            0.0,
            format(run.flags, hidden, grid_pipe),
        );
    }
    job
}

/// Lines of tables narrow enough to render as a grid; wider ones wrap and keep their pipes.
fn gridded_lines(
    text: &str,
    runs: &[markdown::Run],
    wrap_width: f32,
    mono_advance: f32,
) -> HashSet<usize> {
    let tables = markdown::table_lines(runs);
    if tables.is_empty() {
        return HashSet::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut gridded = HashSet::new();
    for table in tables {
        let widest = table
            .clone()
            .filter_map(|l| lines.get(l))
            .map(|l| l.width())
            .max()
            .unwrap_or(0);
        if widest as f32 * mono_advance <= wrap_width {
            gridded.extend(table);
        }
    }
    gridded
}

fn format(flags: Flags, hidden: bool, grid_pipe: bool) -> TextFormat {
    if hidden {
        return TextFormat {
            font_id: FontId::new(HIDDEN_SIZE, FontFamily::Proportional),
            color: Color32::TRANSPARENT,
            // Collapsed fences leave a little padding inside the block background.
            // The table delimiter row must stay thin so the grid shift lines up.
            line_height: Some(if flags.table_rule {
                HIDDEN_SIZE
            } else {
                FENCE_PADDING
            }),
            ..Default::default()
        };
    }

    let monospace = flags.code || flags.code_block || flags.table;
    let size = heading_size(flags.heading).unwrap_or(if monospace {
        theme::CODE_SIZE
    } else {
        theme::BODY_SIZE
    });
    let family = if monospace {
        FontFamily::Monospace
    } else {
        theme::family(flags.bold || flags.heading > 0, flags.italic || flags.quote)
    };

    TextFormat {
        font_id: FontId::new(size, family),
        color: if grid_pipe {
            Color32::TRANSPARENT
        } else {
            color(flags)
        },
        // Code blocks get one box painted by the editor; only inline code uses per-run backgrounds.
        background: if flags.code && !flags.code_block {
            theme::code_background()
        } else {
            Color32::TRANSPARENT
        },
        line_height: Some(size * line_height_factor(flags, monospace)),
        strikethrough: if flags.strike {
            Stroke::new(1.0, theme::muted())
        } else {
            Stroke::NONE
        },
        underline: if flags.link {
            Stroke::new(1.0, theme::accent())
        } else {
            Stroke::NONE
        },
        ..Default::default()
    }
}

fn line_height_factor(flags: Flags, monospace: bool) -> f32 {
    if flags.table {
        TABLE_LINE_FACTOR
    } else if flags.heading > 0 {
        1.35
    } else if monospace {
        1.6
    } else {
        1.65
    }
}

fn color(flags: Flags) -> Color32 {
    if flags.marker || flags.fence || flags.table_pipe || flags.table_rule {
        theme::muted()
    } else if flags.table_head || flags.link || flags.list_marker {
        theme::accent()
    } else if flags.quote {
        theme::quote_text()
    } else {
        theme::text()
    }
}

fn heading_size(level: u8) -> Option<f32> {
    match level {
        0 => None,
        1 => Some(32.0),
        2 => Some(26.0),
        3 => Some(21.0),
        _ => Some(18.0),
    }
}

/// Grows `active` to cover every table it touches, so a table is edited as raw text as a whole.
pub fn expand_to_tables(
    active: RangeInclusive<usize>,
    tables: &[RangeInclusive<usize>],
) -> RangeInclusive<usize> {
    let (mut start, mut end) = (*active.start(), *active.end());
    for table in tables {
        if *table.end() >= start && *table.start() <= end {
            start = start.min(*table.start());
            end = end.max(*table.end());
        }
    }
    start..=end
}

/// Lines touched by the selection; their markdown syntax stays visible for editing.
pub fn active_lines(text: &str, cursor: Option<(usize, usize)>) -> RangeInclusive<usize> {
    let Some((a, b)) = cursor else {
        return usize::MAX..=usize::MAX;
    };
    let (start, end) = (a.min(b), a.max(b));
    let line_at = |char_index: usize| text.chars().take(char_index).filter(|&c| c == '\n').count();
    line_at(start)..=line_at(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_lines_follow_cursor() {
        assert_eq!(active_lines("a\nb\nc", Some((0, 0))), 0..=0);
        assert_eq!(active_lines("a\nb\nc", Some((2, 2))), 1..=1);
        assert_eq!(active_lines("a\nb\nc", Some((4, 0))), 0..=2);
    }

    #[test]
    fn no_cursor_means_nothing_is_active() {
        assert!(!active_lines("a", None).contains(&0));
    }

    #[test]
    fn expand_covers_whole_touched_table_only() {
        let tables = [2..=4, 8..=9];
        assert_eq!(expand_to_tables(3..=3, &tables), 2..=4);
        assert_eq!(expand_to_tables(0..=2, &tables), 0..=4);
        assert_eq!(expand_to_tables(5..=6, &tables), 5..=6);
        assert_eq!(
            expand_to_tables(usize::MAX..=usize::MAX, &tables),
            usize::MAX..=usize::MAX
        );
    }

    #[test]
    fn table_rule_row_collapses_unless_active() {
        let text = "| a |\n|---|\n| 1 |\n";
        let rule_size = |active: RangeInclusive<usize>| {
            let job = layout_job(text, &active, 500.0, 8.0);
            let at = text.find("|---").unwrap();
            let section = job
                .sections
                .iter()
                .find(|s| s.byte_range.start.0 <= at && at < s.byte_range.end.0)
                .unwrap();
            section.format.font_id.size
        };
        assert_eq!(rule_size(usize::MAX..=usize::MAX), HIDDEN_SIZE);
        assert!(rule_size(0..=2) > HIDDEN_SIZE);
    }

    #[test]
    fn table_cells_keep_inline_syntax_visible() {
        let text = "| **b** |\n|---|\n";
        let job = layout_job(text, &(usize::MAX..=usize::MAX), 500.0, 8.0);
        let at = text.find("**b").unwrap();
        let section = job
            .sections
            .iter()
            .find(|s| s.byte_range.start.0 <= at && at < s.byte_range.end.0)
            .unwrap();
        assert!(section.format.font_id.size > HIDDEN_SIZE);
    }

    #[test]
    fn table_pipes_go_invisible_only_when_rendered_and_narrow() {
        let text = "| a |\n|---|\n| 1 |\n";
        let pipe_color = |active: RangeInclusive<usize>, wrap: f32| {
            let job = layout_job(text, &active, wrap, 8.0);
            job.sections
                .iter()
                .find(|s| s.byte_range.start.0 == 0)
                .unwrap()
                .format
                .color
        };
        let off = usize::MAX..=usize::MAX;
        assert_eq!(pipe_color(off.clone(), 500.0), Color32::TRANSPARENT);
        assert_ne!(pipe_color(0..=2, 500.0), Color32::TRANSPARENT);
        assert_ne!(pipe_color(off, 10.0), Color32::TRANSPARENT);
    }

    #[test]
    fn markers_hide_off_the_active_line_and_show_on_it() {
        let text = "**b**\n**c**";
        let job = layout_job(text, &(0..=0), 500.0, 8.0);
        let sizes: Vec<f32> = job.sections.iter().map(|s| s.format.font_id.size).collect();
        assert!(sizes[0] > HIDDEN_SIZE, "active line marker visible");
        let last_marker = job.sections.last().unwrap();
        assert_eq!(last_marker.format.font_id.size, HIDDEN_SIZE);
    }
}
