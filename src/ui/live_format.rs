//! Turns markdown runs into a styled egui layout so the editor renders as you type.

use std::ops::RangeInclusive;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontFamily, FontId, Stroke};

use crate::markdown::{self, Flags};
use crate::theme;

/// Syntax shrinks to this size (and goes transparent) instead of being removed, so cursor math stays valid.
const FENCE_PADDING: f32 = 10.0;
const HIDDEN_SIZE: f32 = 1.0;

pub fn layout_job(text: &str, active: &RangeInclusive<usize>, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let runs = markdown::runs(text);
    let blocks = markdown::code_block_lines(&runs);
    let is_active = |line: &usize| active.contains(line);
    // Cursor anywhere inside a block reveals its fences, so they can always be reached and edited.
    let block_active = |line: usize| {
        blocks
            .iter()
            .find(|b| b.contains(&line))
            .is_some_and(|b| b.clone().any(|l| is_active(&l)))
    };

    for run in &runs {
        let hidden = (run.flags.marker && !is_active(&run.line))
            || (run.flags.fence && !block_active(run.line));
        job.append(&text[run.range.clone()], 0.0, format(run.flags, hidden));
    }
    job
}

fn format(flags: Flags, hidden: bool) -> TextFormat {
    if hidden {
        return TextFormat {
            font_id: FontId::new(HIDDEN_SIZE, FontFamily::Proportional),
            color: Color32::TRANSPARENT,
            // Collapsed fences leave a little padding inside the block background.
            line_height: Some(FENCE_PADDING),
            ..Default::default()
        };
    }

    let monospace = flags.code || flags.code_block;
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
        color: color(flags),
        // Code blocks get one box painted by the editor; only inline code uses per-run backgrounds.
        background: if flags.code && !flags.code_block {
            theme::code_background()
        } else {
            Color32::TRANSPARENT
        },
        line_height: Some(size * if monospace { 1.6 } else { 1.65 }),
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

fn color(flags: Flags) -> Color32 {
    if flags.marker || flags.fence {
        theme::muted()
    } else if flags.link {
        theme::accent()
    } else if flags.quote {
        theme::muted()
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
    fn markers_hide_off_the_active_line_and_show_on_it() {
        let text = "**b**\n**c**";
        let job = layout_job(text, &(0..=0), 500.0);
        let sizes: Vec<f32> = job.sections.iter().map(|s| s.format.font_id.size).collect();
        assert!(sizes[0] > HIDDEN_SIZE, "active line marker visible");
        let last_marker = job.sections.last().unwrap();
        assert_eq!(last_marker.format.font_id.size, HIDDEN_SIZE);
    }
}
