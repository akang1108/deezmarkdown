//! Maps markdown source to per-run style flags for the live editor.
//!
//! Styling is computed per byte so overlapping constructs (bold inside a heading) compose naturally.

use std::ops::{Range, RangeInclusive};

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Flags {
    /// 0 for non-headings, otherwise 1..=6.
    pub heading: u8,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub code_block: bool,
    /// Code fence lines (```), always shown dimmed so they stay easy to click and edit.
    pub fence: bool,
    pub link: bool,
    pub quote: bool,
    /// The `-`, `*`, `+` or `1.` that starts a list item; stays visible but accented.
    pub list_marker: bool,
    /// Syntax characters (`**`, `#`, `[`…) that are hidden unless the cursor is on their line.
    pub marker: bool,
    pub table: bool,
    pub table_head: bool,
    pub table_pipe: bool,
    /// The `|---|---|` delimiter row, collapsed unless the cursor is in the table.
    pub table_rule: bool,
}

/// A stretch of text sharing one style, never spanning a line break.
#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub range: Range<usize>,
    pub line: usize,
    pub flags: Flags,
}

pub fn runs(text: &str) -> Vec<Run> {
    let flags = byte_flags(text);
    let mut runs: Vec<Run> = Vec::new();
    let mut line = 0;

    for (i, ch) in text.char_indices() {
        let end = i + ch.len_utf8();
        let current = flags[i];
        match runs.last_mut() {
            Some(last) if last.flags == current && last.line == line => last.range.end = end,
            _ => runs.push(Run {
                range: i..end,
                line,
                flags: current,
            }),
        }
        if ch == '\n' {
            line += 1;
        }
    }
    runs
}

/// Line ranges of each code block (fences included), in document order.
pub fn code_block_lines(runs: &[Run]) -> Vec<RangeInclusive<usize>> {
    block_lines(runs, |f| f.code_block)
}

/// Line ranges of each blockquote, in document order.
pub fn quote_lines(runs: &[Run]) -> Vec<RangeInclusive<usize>> {
    block_lines(runs, |f| f.quote)
}

fn block_lines(runs: &[Run], pick: impl Fn(&Flags) -> bool) -> Vec<RangeInclusive<usize>> {
    let mut blocks: Vec<RangeInclusive<usize>> = Vec::new();
    for run in runs.iter().filter(|r| pick(&r.flags)) {
        match blocks.last_mut() {
            Some(b) if run.line <= *b.end() + 1 => {
                *b = *b.start()..=run.line.max(*b.end());
            }
            _ => blocks.push(run.line..=run.line),
        }
    }
    blocks
}

/// Line ranges of each table (header and delimiter rows included), in document order.
pub fn table_lines(runs: &[Run]) -> Vec<RangeInclusive<usize>> {
    let mut tables: Vec<RangeInclusive<usize>> = Vec::new();
    for run in runs.iter().filter(|r| r.flags.table) {
        match tables.last_mut() {
            Some(t) if run.line <= *t.end() + 1 => {
                *t = *t.start()..=run.line.max(*t.end());
            }
            _ => tables.push(run.line..=run.line),
        }
    }
    tables
}

fn byte_flags(text: &str) -> Vec<Flags> {
    let mut flags = vec![Flags::default(); text.len()];
    let options =
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;

    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        let Event::Start(tag) = &event else {
            if let Event::Code(_) = event {
                let ticks = leading_run(&text[range.clone()], b'`');
                paint(&mut flags, range.clone(), |f| f.code = true);
                mark_edges(&mut flags, &range, ticks);
            }
            continue;
        };
        match tag {
            Tag::Heading { level, .. } => {
                let level = *level as u8;
                paint(&mut flags, range.clone(), |f| f.heading = level);
                mark_atx_prefix(text, &mut flags, &range);
            }
            Tag::Strong => {
                paint(&mut flags, range.clone(), |f| f.bold = true);
                mark_edges(&mut flags, &range, 2);
            }
            Tag::Emphasis => {
                paint(&mut flags, range.clone(), |f| f.italic = true);
                mark_edges(&mut flags, &range, 1);
            }
            Tag::Strikethrough => {
                let width = leading_run(&text[range.clone()], b'~').min(2);
                paint(&mut flags, range.clone(), |f| f.strike = true);
                mark_edges(&mut flags, &range, width);
            }
            Tag::CodeBlock(kind) => {
                paint(&mut flags, range.clone(), |f| f.code_block = true);
                if matches!(kind, CodeBlockKind::Fenced(_)) {
                    mark_fence_lines(text, &mut flags, &range);
                }
            }
            Tag::Table(_) => {
                paint(&mut flags, range.clone(), |f| f.table = true);
                mark_table_syntax(text, &mut flags, &range);
            }
            Tag::Link { .. } | Tag::Image { .. } => {
                paint(&mut flags, range.clone(), |f| f.link = true);
                mark_link_syntax(text, &mut flags, &range);
            }
            Tag::Item => {
                let token = text[range.clone()]
                    .find(char::is_whitespace)
                    .unwrap_or(range.len());
                paint(&mut flags, range.start..range.start + token, |f| {
                    f.list_marker = true;
                });
            }
            Tag::BlockQuote(_) => {
                paint(&mut flags, range.clone(), |f| f.quote = true);
                mark_quote_prefixes(text, &mut flags, &range);
            }
            _ => {}
        }
    }
    flags
}

fn paint(flags: &mut [Flags], range: Range<usize>, apply: impl Fn(&mut Flags)) {
    for f in &mut flags[range] {
        apply(f);
    }
}

fn mark(flags: &mut [Flags], range: Range<usize>) {
    paint(flags, range, |f| f.marker = true);
}

fn leading_run(s: &str, byte: u8) -> usize {
    s.bytes().take_while(|&b| b == byte).count()
}

/// Marks `width` bytes at both ends of `range` as syntax.
fn mark_edges(flags: &mut [Flags], range: &Range<usize>, width: usize) {
    if range.len() < width * 2 {
        return;
    }
    mark(flags, range.start..range.start + width);
    mark(flags, range.end - width..range.end);
}

fn mark_atx_prefix(text: &str, flags: &mut [Flags], range: &Range<usize>) {
    let s = &text[range.clone()];
    let hashes = leading_run(s, b'#');
    if hashes == 0 {
        return;
    }
    let spaces = leading_run(&s[hashes..], b' ');
    mark(flags, range.start..range.start + hashes + spaces);
}

fn mark_fence(flags: &mut [Flags], range: Range<usize>) {
    paint(flags, range, |f| f.fence = true);
}

fn mark_fence_lines(text: &str, flags: &mut [Flags], range: &Range<usize>) {
    let s = &text[range.clone()];
    let first_end = s.find('\n').unwrap_or(s.len());
    // Include the newline so a hidden fence line collapses fully instead of leaving a blank row.
    let first_end = (first_end + 1).min(s.len());
    mark_fence(flags, range.start..range.start + first_end);

    let trimmed = s.trim_end_matches('\n');
    let last_start = trimmed.rfind('\n').map_or(0, |i| i + 1);
    let last = trimmed[last_start..].trim_start();
    if last_start > first_end && (last.starts_with("```") || last.starts_with("~~~")) {
        let end = (trimmed.len() + 1).min(s.len());
        mark_fence(flags, range.start + last_start..range.start + end);
    }
}

fn mark_link_syntax(text: &str, flags: &mut [Flags], range: &Range<usize>) {
    let s = &text[range.clone()];
    let open = if s.starts_with("![") {
        2
    } else if s.starts_with('[') {
        1
    } else {
        return;
    };
    let Some(close) = s.rfind("](") else {
        return;
    };
    mark(flags, range.start..range.start + open);
    mark(flags, range.start + close..range.end);
}

fn mark_table_syntax(text: &str, flags: &mut [Flags], range: &Range<usize>) {
    let mut offset = range.start;
    for (index, line) in text[range.clone()].split_inclusive('\n').enumerate() {
        match index {
            0 => paint(
                flags,
                offset..offset + line.trim_end_matches('\n').len(),
                |f| {
                    f.table_head = true;
                },
            ),
            1 => paint(flags, offset..offset + line.len(), |f| f.table_rule = true),
            _ => {}
        }
        let mut backslashes = 0;
        for (i, byte) in line.bytes().enumerate() {
            // An escaped pipe belongs to the cell text, not the grid.
            if byte == b'|' && backslashes % 2 == 0 {
                flags[offset + i].table_pipe = true;
            }
            backslashes = if byte == b'\\' { backslashes + 1 } else { 0 };
        }
        offset += line.len();
    }
}

fn mark_quote_prefixes(text: &str, flags: &mut [Flags], range: &Range<usize>) {
    let mut offset = range.start;
    for line in text[range.clone()].split_inclusive('\n') {
        let indent = leading_run(line, b' ');
        if line[indent..].starts_with('>') {
            let space = usize::from(line[indent + 1..].starts_with(' '));
            mark(flags, offset..offset + indent + 1 + space);
        }
        offset += line.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags_of(text: &str, runs: &[Run], needle: &str) -> Flags {
        let at = text.find(needle).unwrap();
        runs.iter()
            .find(|r| r.range.contains(&at))
            .unwrap_or_else(|| panic!("no run at {at}"))
            .flags
    }

    #[test]
    fn list_item_marks_bullet_and_ordinal() {
        let text = "- a\n1. b\n";
        let r = runs(text);
        assert!(flags_of(text, &r, "- ").list_marker);
        assert!(!flags_of(text, &r, "a").list_marker);
        assert!(flags_of(text, &r, "1.").list_marker);
    }

    #[test]
    fn quote_lines_group_consecutive_lines() {
        let r = runs("> a\n> b\n\nc\n");
        assert_eq!(quote_lines(&r), vec![0..=1]);
    }

    #[test]
    fn heading_marks_prefix_and_sizes_text() {
        let text = "## Title\n";
        let r = runs(text);
        assert!(flags_of(text, &r, "##").marker);
        let title = flags_of(text, &r, "Title");
        assert_eq!(title.heading, 2);
        assert!(!title.marker);
    }

    #[test]
    fn bold_marks_delimiters_only() {
        let text = "a **bold** b";
        let r = runs(text);
        assert!(flags_of(text, &r, "**bold").marker);
        let body = flags_of(text, &r, "bold");
        assert!(body.bold && !body.marker);
        assert!(!flags_of(text, &r, "a ").bold);
    }

    #[test]
    fn inline_code_marks_backticks() {
        let text = "x `y` z";
        let r = runs(text);
        assert!(flags_of(text, &r, "`y").marker);
        assert!(flags_of(text, &r, "y").code);
    }

    #[test]
    fn link_hides_brackets_and_url() {
        let text = "[txt](http://x.y)";
        let r = runs(text);
        assert!(flags_of(text, &r, "[").marker);
        let label = flags_of(text, &r, "txt");
        assert!(label.link && !label.marker);
        assert!(flags_of(text, &r, "](").marker);
        assert!(flags_of(text, &r, "http").marker);
    }

    #[test]
    fn fenced_block_marks_fence_lines() {
        let text = "```rust\nlet x;\n```\n";
        let r = runs(text);
        assert!(flags_of(text, &r, "```rust").fence);
        let body = flags_of(text, &r, "let");
        assert!(body.code_block && !body.fence);
        assert!(flags_of(text, &r[1..], "```\n").fence);
    }

    #[test]
    fn code_block_lines_cover_fences_and_blank_lines() {
        let text = "a\n\n```\nx\n\ny\n```\nb\n";
        let blocks = code_block_lines(&runs(text));
        assert_eq!(blocks, vec![2..=6]);
    }

    #[test]
    fn quote_prefix_is_marker_on_every_line() {
        let text = "> a\n> b\n";
        let r = runs(text);
        assert!(flags_of(text, &r, "> a").marker);
        assert!(flags_of(text, &r, "> b").marker);
        assert!(flags_of(text, &r, "a").quote);
    }

    #[test]
    fn table_flags_head_rule_and_pipes() {
        let text = "intro\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nafter\n";
        let r = runs(text);
        assert!(flags_of(text, &r, "| a").table_head);
        assert!(flags_of(text, &r, "| a").table_pipe);
        assert!(!flags_of(text, &r, "a |").table_pipe);
        assert!(flags_of(text, &r, "|---").table_rule);
        let body = flags_of(text, &r, "1 ");
        assert!(body.table && !body.table_head && !body.table_rule);
        assert!(!flags_of(text, &r, "intro").table);
        assert!(!flags_of(text, &r, "after").table);
    }

    #[test]
    fn escaped_pipe_is_cell_text() {
        let text = "| a \\| b | c |\n|---|---|\n";
        let r = runs(text);
        assert!(!flags_of(text, &r, "\\|").table_pipe);
        assert!(flags_of(text, &r, "| c").table_pipe);
    }

    #[test]
    fn table_lines_cover_whole_table() {
        let text = "x\n\n| a |\n|---|\n| 1 |\n\ny\n\n| b |\n|---|\n";
        assert_eq!(table_lines(&runs(text)), vec![2..=4, 8..=9]);
    }

    #[test]
    fn runs_split_on_lines_and_cover_all_text() {
        let text = "one\ntwo\n\nthree";
        let r = runs(text);
        assert_eq!(r.iter().map(|r| r.range.len()).sum::<usize>(), text.len());
        assert_eq!(r.last().unwrap().line, 3);
    }

    #[test]
    fn multibyte_text_does_not_panic() {
        let text = "# héllo **wörld** 日本語 `ç`";
        let r = runs(text);
        assert_eq!(r.iter().map(|r| r.range.len()).sum::<usize>(), text.len());
    }
}
