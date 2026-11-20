//! Pads markdown table columns to a common width so the source lines up in a monospace font.

use std::ops::RangeInclusive;

use unicode_width::UnicodeWidthStr;

use crate::markdown;

/// A GFM delimiter cell needs at least three characters (`---`, `:-:`).
const MIN_WIDTH: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Align {
    None,
    Left,
    Center,
    Right,
}

/// One replaced stretch of text, in char indices of the old text.
#[derive(Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub old_len: usize,
    pub new_len: usize,
}

#[derive(Debug)]
pub struct Reformatted {
    pub text: String,
    pub edits: Vec<Edit>,
}

impl Reformatted {
    /// Where a char index of the old text lands in the new one.
    pub fn remap(&self, index: usize) -> usize {
        let mut shifted = index;
        for edit in &self.edits {
            if edit.start + edit.old_len <= index {
                shifted = shifted + edit.new_len - edit.old_len;
            } else if edit.start < index {
                shifted = shifted - (index - edit.start) + (index - edit.start).min(edit.new_len);
            }
        }
        shifted
    }
}

/// Aligns every table in `text`, as when a file is opened.
pub fn tidy(text: &str) -> Option<String> {
    let tables = markdown::table_lines(&markdown::runs(text));
    reformat(text, &tables, &(usize::MAX..=usize::MAX)).map(|r| r.text)
}

/// Aligns every table whose lines don't intersect `keep`; None when nothing changes.
pub fn reformat(
    text: &str,
    tables: &[RangeInclusive<usize>],
    keep: &RangeInclusive<usize>,
) -> Option<Reformatted> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::with_capacity(text.len());
    let mut edits = Vec::new();
    let mut chars_before = 0;
    let mut line = 0;

    while line < lines.len() {
        let idle = tables
            .iter()
            .find(|t| *t.start() == line && (t.end() < keep.start() || t.start() > keep.end()));
        let rewritten = idle.and_then(|t| {
            let end = (*t.end()).min(lines.len() - 1);
            let bodies: Vec<&str> = lines[line..=end].iter().map(|l| body(l)).collect();
            format_lines(&bodies).map(|new| (end, new))
        });
        let Some((end, new)) = rewritten else {
            out.push_str(lines[line]);
            chars_before += lines[line].chars().count();
            line += 1;
            continue;
        };

        let old_text: String = lines[line..=end].concat();
        let new_text: String = lines[line..=end]
            .iter()
            .zip(&new)
            .map(|(original, row)| format!("{row}{}", &original[body(original).len()..]))
            .collect();
        let old_len = old_text.chars().count();
        if new_text != old_text {
            edits.push(Edit {
                start: chars_before,
                old_len,
                new_len: new_text.chars().count(),
            });
        }
        out.push_str(&new_text);
        chars_before += old_len;
        line = end + 1;
    }

    if edits.is_empty() {
        return None;
    }
    Some(Reformatted { text: out, edits })
}

/// The line without its terminator.
fn body(line: &str) -> &str {
    line.trim_end_matches('\n').trim_end_matches('\r')
}

/// Aligned rows for a table's source lines, or None when it can't be rewritten without losing data.
fn format_lines(lines: &[&str]) -> Option<Vec<String>> {
    // Anything indented or quoted belongs to an enclosing block whose prefix we'd destroy.
    if lines.len() < 2 || lines.iter().any(|l| l.starts_with([' ', '\t', '>'])) {
        return None;
    }
    let header = split_row(lines[0]);
    let aligns: Vec<Align> = split_row(lines[1])
        .iter()
        .map(|cell| parse_align(cell))
        .collect::<Option<_>>()?;
    let columns = header.len();
    if aligns.len() != columns {
        return None;
    }

    let mut rows = vec![header];
    for line in &lines[2..] {
        let mut cells = split_row(line);
        if cells.len() > columns {
            return None;
        }
        cells.resize(columns, String::new());
        rows.push(cells);
    }

    let widths: Vec<usize> = (0..columns)
        .map(|c| {
            rows.iter()
                .map(|row| row[c].width())
                .max()
                .unwrap_or(0)
                .max(MIN_WIDTH)
        })
        .collect();

    let mut formatted = vec![render_row(&rows[0], &widths, &aligns)];
    formatted.push(render_rule(&widths, &aligns));
    formatted.extend(rows[1..].iter().map(|r| render_row(r, &widths, &aligns)));
    Some(formatted)
}

/// Cells of a row, without the optional outer pipes; `\|` stays inside its cell.
fn split_row(line: &str) -> Vec<String> {
    let line = line.trim();
    let mut cells = vec![String::new()];
    let mut escaped = false;
    for c in line.chars() {
        if c == '|' && !escaped {
            cells.push(String::new());
        } else if let Some(cell) = cells.last_mut() {
            cell.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    if line.starts_with('|') {
        cells.remove(0);
    }
    if cells.len() > 1 && cells.last().is_some_and(|c| c.trim().is_empty()) && line.ends_with('|') {
        cells.pop();
    }
    cells.iter().map(|c| c.trim().to_owned()).collect()
}

fn parse_align(cell: &str) -> Option<Align> {
    let dashes = cell.trim_matches(':');
    if dashes.is_empty() || !dashes.chars().all(|c| c == '-') {
        return None;
    }
    Some(match (cell.starts_with(':'), cell.ends_with(':')) {
        (true, true) => Align::Center,
        (true, false) => Align::Left,
        (false, true) => Align::Right,
        (false, false) => Align::None,
    })
}

fn render_row(cells: &[String], widths: &[usize], aligns: &[Align]) -> String {
    let padded: Vec<String> = cells
        .iter()
        .zip(widths.iter().zip(aligns))
        .map(|(cell, (&width, &align))| pad(cell, width, align))
        .collect();
    format!("| {} |", padded.join(" | "))
}

fn pad(cell: &str, width: usize, align: Align) -> String {
    let gap = width - cell.width();
    let (left, right) = match align {
        Align::Right => (gap, 0),
        Align::Center => (gap / 2, gap - gap / 2),
        Align::None | Align::Left => (0, gap),
    };
    format!("{}{cell}{}", " ".repeat(left), " ".repeat(right))
}

fn render_rule(widths: &[usize], aligns: &[Align]) -> String {
    let cells: Vec<String> = widths
        .iter()
        .zip(aligns)
        .map(|(&width, &align)| match align {
            Align::None => "-".repeat(width),
            Align::Left => format!(":{}", "-".repeat(width - 1)),
            Align::Right => format!("{}:", "-".repeat(width - 1)),
            Align::Center => format!(":{}:", "-".repeat(width - 2)),
        })
        .collect();
    format!("| {} |", cells.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<&str> {
        text.lines().collect()
    }

    #[test]
    fn pads_columns_to_longest_cell() {
        let out = format_lines(&lines("a|b\n-|-\nlonger|x")).unwrap();
        assert_eq!(
            out,
            vec!["| a      | b   |", "| ------ | --- |", "| longer | x   |"]
        );
    }

    #[test]
    fn keeps_and_applies_alignment() {
        let out = format_lines(&lines("| a | b | c |\n|:--|:-:|--:|\n| 1 | 2 | 3 |")).unwrap();
        assert_eq!(
            out,
            vec![
                "| a   |  b  |   c |",
                "| :-- | :-: | --: |",
                "| 1   |  2  |   3 |"
            ]
        );
    }

    #[test]
    fn wide_characters_use_display_width() {
        let out = format_lines(&lines("| 日本 | x |\n|---|---|\n| a | b |")).unwrap();
        assert_eq!(out[0], "| 日本 | x   |");
        assert_eq!(out[2], "| a    | b   |");
    }

    #[test]
    fn short_rows_are_padded_with_empty_cells() {
        let out = format_lines(&lines("| a | b |\n|---|---|\n| 1 |")).unwrap();
        assert_eq!(out[2], "| 1   |     |");
    }

    #[test]
    fn rows_with_extra_cells_are_left_alone() {
        assert!(format_lines(&lines("| a |\n|---|\n| 1 | 2 |")).is_none());
    }

    #[test]
    fn invalid_delimiter_row_is_left_alone() {
        assert!(format_lines(&lines("| a | b |\n| x | y |\n| 1 | 2 |")).is_none());
        assert!(format_lines(&lines("| a | b |\n|---|\n| 1 | 2 |")).is_none());
    }

    #[test]
    fn indented_or_quoted_tables_are_left_alone() {
        assert!(format_lines(&lines("  | a |\n  |---|")).is_none());
        assert!(format_lines(&lines("> | a |\n> |---|")).is_none());
    }

    #[test]
    fn escaped_pipes_stay_in_their_cell() {
        let out = format_lines(&lines("| a \\| b | c |\n|---|---|")).unwrap();
        assert_eq!(out[0], "| a \\| b | c   |");
    }

    #[test]
    fn empty_cells_survive() {
        let out = format_lines(&lines("| a | | c |\n|---|---|---|")).unwrap();
        assert_eq!(out[0], "| a   |     | c   |");
    }

    #[test]
    fn formatting_is_idempotent() {
        let once = format_lines(&lines("a|b\n-|-\nlonger|x")).unwrap();
        let refs: Vec<&str> = once.iter().map(String::as_str).collect();
        assert_eq!(format_lines(&refs).unwrap(), once);
    }

    #[test]
    fn tidy_rewrites_tables_and_keeps_the_rest() {
        let text = "# T\n\na|b\n-|-\n1|2\n\nend\n";
        assert_eq!(
            tidy(text).unwrap(),
            "# T\n\n| a   | b   |\n| --- | --- |\n| 1   | 2   |\n\nend\n"
        );
        assert_eq!(tidy("no tables here\n"), None);
    }

    #[test]
    fn tidy_preserves_missing_trailing_newline_and_crlf() {
        assert_eq!(
            tidy("a|b\n-|-\n1|2").unwrap(),
            "| a   | b   |\n| --- | --- |\n| 1   | 2   |"
        );
        assert_eq!(
            tidy("a|b\r\n-|-\r\n1|2\r\n").unwrap(),
            "| a   | b   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n"
        );
    }

    #[test]
    fn already_aligned_table_is_unchanged() {
        assert_eq!(tidy("| a   | b   |\n| --- | --- |\n| 1   | 2   |\n"), None);
    }

    #[test]
    fn reformat_skips_the_table_under_the_cursor() {
        let text = "a|b\n-|-\n1|2\n\nc|d\n-|-\n3|4\n";
        let tables = markdown::table_lines(&markdown::runs(text));
        let out = reformat(text, &tables, &(5..=5)).unwrap();
        assert!(out.text.starts_with("| a   | b   |"));
        assert!(out.text.ends_with("c|d\n-|-\n3|4\n"));
    }

    #[test]
    fn remap_shifts_cursor_by_earlier_edits_only() {
        let text = "a|b\n-|-\n1|2\n\nend\n";
        let tables = markdown::table_lines(&markdown::runs(text));
        let out = reformat(text, &tables, &(usize::MAX..=usize::MAX)).unwrap();
        let end_old = text.find("end").unwrap();
        let end_new = out.text.find("end").unwrap();
        assert_eq!(out.remap(end_old), end_new);
        assert_eq!(out.remap(0), 0);
    }
}
