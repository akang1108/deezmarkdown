//! Modal editing engine: a state machine over a char buffer, driven by [`Input`]s.
//!
//! Insert mode is left to the text widget; the engine only watches for Esc there.

use std::ops::Range as StdRange;

use crate::search::{self, Query};

const MAX_COUNT: usize = 1_000_000;
const MAX_SEARCH_REPEAT: usize = 1_000;
const UNDO_DEPTH: usize = 100;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Visual,
    VisualLine,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Insert => "INSERT",
            Mode::Visual => "VISUAL",
            Mode::VisualLine => "V-LINE",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Char(char),
    Esc,
    Enter,
    Backspace,
    Left,
    Right,
    Up,
    Down,
    Ctrl(char),
}

#[derive(Default, Debug)]
pub struct Outcome {
    pub changed: bool,
    /// Cursor range (primary, secondary) the text widget should adopt.
    pub selection: Option<(usize, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Delete,
    Change,
    Yank,
}

impl Op {
    fn key(self) -> char {
        match self {
            Op::Delete => 'd',
            Op::Change => 'c',
            Op::Yank => 'y',
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Prefix {
    G,
    Find { forward: bool, till: bool },
    Replace,
    Inner,
    Around,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Exclusive,
    Inclusive,
    Linewise,
}

#[derive(Clone, Copy, Debug)]
struct Motion {
    target: usize,
    kind: Kind,
    /// Column that `j`/`k` keep aiming for.
    goal: Option<usize>,
}

enum Found {
    NotAMotion,
    Failed,
    Motion(Motion),
}

/// A span to operate on; `end` is exclusive and, for linewise spans, excludes the last newline.
#[derive(Clone, Copy, Debug)]
struct Span {
    start: usize,
    end: usize,
    linewise: bool,
}

#[derive(Clone, Default, Debug)]
struct Register {
    text: String,
    linewise: bool,
}

struct Snapshot {
    chars: Vec<char>,
    cursor: usize,
}

struct Prompt {
    forward: bool,
    input: String,
}

struct SearchState {
    pattern: String,
    forward: bool,
    whole_word: bool,
}

#[derive(Clone, Copy)]
struct FindState {
    ch: char,
    forward: bool,
    till: bool,
}

#[derive(Default)]
pub struct Vim {
    mode: Mode,
    cursor: usize,
    anchor: usize,
    goal: Option<usize>,
    count_before: Option<usize>,
    count_after: Option<usize>,
    op: Option<Op>,
    prefix: Option<Prefix>,
    register: Register,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    search: Option<SearchState>,
    highlight: bool,
    prompt: Option<Prompt>,
    last_find: Option<FindState>,
    message: Option<String>,
    /// Range last handed to the widget; a different one means the mouse moved it.
    last_written: Option<(usize, usize)>,
}

struct Buf {
    chars: Vec<char>,
}

impl Buf {
    fn len(&self) -> usize {
        self.chars.len()
    }

    fn line_start(&self, i: usize) -> usize {
        let mut i = i.min(self.len());
        while i > 0 && self.chars[i - 1] != '\n' {
            i -= 1;
        }
        i
    }

    /// Index of the line's newline, or the buffer length on the last line.
    fn line_end(&self, i: usize) -> usize {
        let mut i = i.min(self.len());
        while i < self.len() && self.chars[i] != '\n' {
            i += 1;
        }
        i
    }

    fn line_index(&self, i: usize) -> usize {
        self.chars[..i.min(self.len())]
            .iter()
            .filter(|&&c| c == '\n')
            .count()
    }

    fn line_count(&self) -> usize {
        self.chars.iter().filter(|&&c| c == '\n').count() + 1
    }

    fn line_starts(&self) -> Vec<usize> {
        let mut starts = vec![0];
        starts.extend(
            self.chars
                .iter()
                .enumerate()
                .filter(|&(_, &c)| c == '\n')
                .map(|(i, _)| i + 1),
        );
        starts
    }

    fn line_start_of(&self, line: usize) -> usize {
        if line == 0 {
            return 0;
        }
        self.chars
            .iter()
            .enumerate()
            .filter(|&(_, &c)| c == '\n')
            .nth(line - 1)
            .map_or(self.len(), |(i, _)| i + 1)
    }

    /// First non-blank column of the line, or its end when the line is blank.
    fn first_nonblank(&self, i: usize) -> usize {
        let end = self.line_end(i);
        let mut j = self.line_start(i);
        while j < end && matches!(self.chars[j], ' ' | '\t') {
            j += 1;
        }
        j
    }

    fn text(&self, range: StdRange<usize>) -> String {
        self.chars[range].iter().collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Punct,
}

fn class(c: char, big: bool) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if big || search::is_word(c) {
        Class::Word
    } else {
        Class::Punct
    }
}

fn next_word_start(b: &Buf, i: usize, big: bool) -> usize {
    let n = b.len();
    if i >= n {
        return n;
    }
    let mut j = i;
    let c = class(b.chars[j], big);
    if c != Class::Space {
        while j < n && class(b.chars[j], big) == c {
            j += 1;
        }
    }
    while j < n && class(b.chars[j], big) == Class::Space {
        // An empty line counts as a word.
        if b.chars[j] == '\n' && j > i && b.chars[j - 1] == '\n' {
            return j;
        }
        j += 1;
    }
    j
}

fn next_word_end(b: &Buf, i: usize, big: bool) -> usize {
    let n = b.len();
    let mut j = i + 1;
    while j < n && class(b.chars[j], big) == Class::Space {
        j += 1;
    }
    if j >= n {
        return n.saturating_sub(1);
    }
    let c = class(b.chars[j], big);
    while j + 1 < n && class(b.chars[j + 1], big) == c {
        j += 1;
    }
    j
}

fn prev_word_start(b: &Buf, i: usize, big: bool) -> usize {
    if i == 0 {
        return 0;
    }
    let mut j = i - 1;
    while j > 0 && class(b.chars[j], big) == Class::Space {
        if b.chars[j] == '\n' && b.chars[j - 1] == '\n' {
            return j;
        }
        j -= 1;
    }
    let c = class(b.chars[j], big);
    while j > 0 && class(b.chars[j - 1], big) == c {
        j -= 1;
    }
    j
}

fn run_end(b: &Buf, i: usize, big: bool) -> usize {
    let c = class(b.chars[i], big);
    let mut j = i;
    while j + 1 < b.len() && class(b.chars[j + 1], big) == c {
        j += 1;
    }
    j
}

fn paragraph_target(b: &Buf, cur: usize, forward: bool, count: usize) -> usize {
    let starts = b.line_starts();
    let last = starts.len() - 1;
    let blank = |l: usize| b.line_end(starts[l]) == starts[l];
    let mut l = b.line_index(cur);
    for _ in 0..count {
        if forward {
            while l < last && blank(l) {
                l += 1;
            }
            while l < last && !blank(l) {
                l += 1;
            }
            if l == last && !blank(l) {
                return b.len();
            }
        } else {
            while l > 0 && blank(l) {
                l -= 1;
            }
            while l > 0 && !blank(l) {
                l -= 1;
            }
        }
    }
    starts[l]
}

fn lines_span(b: &Buf, first: usize, last: usize) -> Span {
    let start = b.line_start_of(first);
    let end = b.line_end(b.line_start_of(last));
    Span {
        start,
        end,
        linewise: true,
    }
}

fn motion_span(b: &Buf, cursor: usize, m: &Motion) -> Span {
    let (a, z) = (cursor.min(m.target), cursor.max(m.target));
    match m.kind {
        Kind::Linewise => lines_span(b, b.line_index(a), b.line_index(z)),
        Kind::Inclusive => Span {
            start: a,
            end: (z + 1).min(b.len()),
            linewise: false,
        },
        Kind::Exclusive => {
            let (la, lz) = (b.line_index(a), b.line_index(z));
            // An exclusive motion ending at column 0 stops at the end of the previous line instead.
            if z > a && lz > la && b.line_start(z) == z {
                if a <= b.first_nonblank(a) {
                    return lines_span(b, la, lz - 1);
                }
                return Span {
                    start: a,
                    end: z - 1,
                    linewise: false,
                };
            }
            Span {
                start: a,
                end: z,
                linewise: false,
            }
        }
    }
}

fn find_target(
    b: &Buf,
    cur: usize,
    ch: char,
    forward: bool,
    till: bool,
    count: usize,
    repeat: bool,
) -> Option<Motion> {
    let (ls, le) = (b.line_start(cur), b.line_end(cur));
    let mut found = cur;
    for i in 0..count {
        // Repeating a till-search must hop over the char it is already next to.
        let skip = if till && repeat && i == 0 { 2 } else { 1 };
        found = if forward {
            (found + skip..le).find(|&j| b.chars[j] == ch)?
        } else {
            (ls..found.saturating_sub(skip - 1))
                .rev()
                .find(|&j| b.chars[j] == ch)?
        };
    }
    Some(if forward {
        Motion {
            target: if till { found - 1 } else { found },
            kind: Kind::Inclusive,
            goal: None,
        }
    } else {
        Motion {
            target: if till { found + 1 } else { found },
            kind: Kind::Exclusive,
            goal: None,
        }
    })
}

fn word_object(b: &Buf, i: usize, inner: bool, big: bool) -> Option<Span> {
    if i >= b.len() || b.chars[i] == '\n' {
        return None;
    }
    let (ls, le) = (b.line_start(i), b.line_end(i));
    let c = class(b.chars[i], big);
    let mut start = i;
    while start > ls && class(b.chars[start - 1], big) == c {
        start -= 1;
    }
    let mut end = i + 1;
    while end < le && class(b.chars[end], big) == c {
        end += 1;
    }
    if !inner {
        let before = end;
        if c == Class::Space {
            let word = class(b.chars.get(end).copied().unwrap_or(' '), big);
            while end < le && word != Class::Space && class(b.chars[end], big) == word {
                end += 1;
            }
        } else {
            while end < le && class(b.chars[end], big) == Class::Space {
                end += 1;
            }
            if end == before {
                while start > ls && class(b.chars[start - 1], big) == Class::Space {
                    start -= 1;
                }
            }
        }
    }
    Some(Span {
        start,
        end,
        linewise: false,
    })
}

/// Start and end of the word under (or next after) the cursor on its line.
fn word_under(b: &Buf, i: usize) -> Option<(usize, usize)> {
    let (ls, le) = (b.line_start(i), b.line_end(i));
    let mut at = i;
    while at < le && !search::is_word(b.chars[at]) {
        at += 1;
    }
    if at >= le {
        return None;
    }
    let mut start = at;
    while start > ls && search::is_word(b.chars[start - 1]) {
        start -= 1;
    }
    let mut end = at;
    while end < le && search::is_word(b.chars[end]) {
        end += 1;
    }
    Some((start, end))
}

fn toggle_case(c: char) -> char {
    let mut mapped: Box<dyn Iterator<Item = char>> = if c.is_lowercase() {
        Box::new(c.to_uppercase())
    } else {
        Box::new(c.to_lowercase())
    };
    match (mapped.next(), mapped.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

impl Vim {
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Forgets per-document state (undo, search) but keeps the register, as vim does across buffers.
    pub fn reset(&mut self) {
        let register = std::mem::take(&mut self.register);
        *self = Self {
            register,
            ..Self::default()
        };
    }

    pub fn prompt_line(&self) -> Option<String> {
        self.prompt.as_ref().map(|p| {
            let sigil = if p.forward { '/' } else { '?' };
            format!("{sigil}{}|", p.input)
        })
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// Partially typed command, e.g. `2d`, for the status bar.
    pub fn pending(&self) -> String {
        let mut shown = String::new();
        if let Some(n) = self.count_before {
            shown += &n.to_string();
        }
        if let Some(op) = self.op {
            shown.push(op.key());
        }
        if let Some(n) = self.count_after {
            shown += &n.to_string();
        }
        if let Some(prefix) = self.prefix {
            shown.push(match prefix {
                Prefix::G => 'g',
                Prefix::Find {
                    forward: true,
                    till: false,
                } => 'f',
                Prefix::Find {
                    forward: true,
                    till: true,
                } => 't',
                Prefix::Find {
                    forward: false,
                    till: false,
                } => 'F',
                Prefix::Find {
                    forward: false,
                    till: true,
                } => 'T',
                Prefix::Replace => 'r',
                Prefix::Inner => 'i',
                Prefix::Around => 'a',
            });
        }
        shown
    }

    /// What to highlight in the text: the live prompt input, else the last search.
    pub fn highlight(&self) -> Option<Query> {
        if let Some(prompt) = &self.prompt {
            return Query::new(&prompt.input, false);
        }
        let search = self.search.as_ref().filter(|_| self.highlight)?;
        Query::new(&search.pattern, search.whole_word)
    }

    /// Applies the inputs to `text`; `current` is the widget's cursor range as (primary, secondary).
    pub fn process(
        &mut self,
        text: &mut String,
        current: (usize, usize),
        inputs: &[Input],
        page: usize,
    ) -> Outcome {
        if self.mode == Mode::Insert {
            self.cursor = current.0;
            if inputs.is_empty() {
                return Outcome::default();
            }
        } else if inputs.is_empty() && self.last_written == Some(current) {
            return Outcome::default();
        }

        let mut b = Buf {
            chars: text.chars().collect(),
        };
        let mut out = Outcome::default();
        let mut touched = self.adopt(&b, current);
        for &input in inputs {
            touched = true;
            self.handle(&mut b, input, page, &mut out);
        }
        if out.changed {
            *text = b.chars.iter().collect();
        }
        if touched {
            let selection = self.selection(&b);
            self.last_written = (self.mode != Mode::Insert).then_some(selection);
            out.selection = Some(selection);
        }
        out
    }

    /// Takes over a cursor the widget moved itself (a mouse click or drag).
    fn adopt(&mut self, b: &Buf, current: (usize, usize)) -> bool {
        if self.mode == Mode::Insert || self.last_written == Some(current) {
            return false;
        }
        let (primary, secondary) = current;
        if primary == secondary {
            self.mode = Mode::Normal;
            self.cursor = primary;
        } else {
            self.mode = Mode::Visual;
            self.anchor = secondary;
            self.cursor = if primary > secondary {
                primary - 1
            } else {
                primary
            };
        }
        self.goal = None;
        self.clamp(b);
        self.last_written = Some(current);
        self.mode == Mode::Normal && self.selection(b) != current
    }

    fn selection(&self, b: &Buf) -> (usize, usize) {
        let (lo, hi) = (self.anchor.min(self.cursor), self.anchor.max(self.cursor));
        match self.mode {
            Mode::Normal | Mode::Insert => (self.cursor, self.cursor),
            Mode::Visual => {
                let hi = (hi + 1).min(b.len());
                if self.cursor >= self.anchor {
                    (hi, lo)
                } else {
                    (lo, hi)
                }
            }
            Mode::VisualLine => {
                let start = b.line_start(lo);
                let end = (b.line_end(hi) + 1).min(b.len());
                if self.cursor >= self.anchor {
                    (end, start)
                } else {
                    (start, end)
                }
            }
        }
    }

    fn handle(&mut self, b: &mut Buf, input: Input, page: usize, out: &mut Outcome) {
        if self.prompt.is_some() {
            self.prompt_input(b, input, out);
            return;
        }
        if self.mode == Mode::Insert {
            if input == Input::Esc {
                self.leave_insert(b);
            }
            return;
        }
        self.message = None;
        let as_key = match input {
            Input::Esc => return self.escape(b),
            Input::Char(c) => c,
            Input::Ctrl(c) => return self.ctrl(b, c, page, out),
            Input::Left | Input::Backspace => 'h',
            Input::Right => 'l',
            Input::Up => 'k',
            Input::Down | Input::Enter => 'j',
        };
        if self.prefix.is_some() && !matches!(input, Input::Char(_)) {
            self.reset_pending();
        } else {
            self.key(b, as_key, out);
        }
    }

    fn reset_pending(&mut self) {
        self.op = None;
        self.count_before = None;
        self.count_after = None;
        self.prefix = None;
    }

    fn count(&self) -> Option<usize> {
        match (self.count_before, self.count_after) {
            (None, None) => None,
            (before, after) => Some(
                before
                    .unwrap_or(1)
                    .saturating_mul(after.unwrap_or(1))
                    .min(MAX_COUNT),
            ),
        }
    }

    /// Keeps the normal-mode cursor on a character, never on the newline of a non-empty line.
    fn clamp(&mut self, b: &Buf) {
        if self.mode == Mode::Insert {
            return;
        }
        let n = b.len();
        if self.cursor >= n {
            self.cursor = if n == 0 || b.chars[n - 1] == '\n' {
                n
            } else {
                n - 1
            };
        } else if b.chars[self.cursor] == '\n' && self.cursor > b.line_start(self.cursor) {
            self.cursor -= 1;
        }
    }

    fn checkpoint(&mut self, b: &Buf) {
        self.undo.push(Snapshot {
            chars: b.chars.clone(),
            cursor: self.cursor,
        });
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn enter_insert(&mut self) {
        self.mode = Mode::Insert;
        self.last_written = None;
        self.goal = None;
        self.reset_pending();
    }

    fn leave_insert(&mut self, b: &Buf) {
        self.mode = Mode::Normal;
        // An insert that typed nothing shouldn't leave an empty undo step behind.
        if self.undo.last().is_some_and(|s| s.chars == b.chars) {
            self.undo.pop();
        }
        if self.cursor > b.line_start(self.cursor) {
            self.cursor -= 1;
        }
        self.goal = None;
        self.clamp(b);
    }

    fn escape(&mut self, b: &Buf) {
        let was_idle = self.op.is_none()
            && self.prefix.is_none()
            && self.count_before.is_none()
            && self.count_after.is_none();
        self.reset_pending();
        if self.mode != Mode::Normal {
            self.mode = Mode::Normal;
        } else if was_idle {
            self.highlight = false;
        }
        self.clamp(b);
    }

    fn key(&mut self, b: &mut Buf, c: char, out: &mut Outcome) {
        if let Some(prefix) = self.prefix.take() {
            self.resolve_prefix(b, prefix, c, out);
            return;
        }
        if let Some(digit) = c.to_digit(10) {
            let slot = if self.op.is_some() {
                &mut self.count_after
            } else {
                &mut self.count_before
            };
            if digit != 0 || slot.is_some() {
                let next = slot
                    .unwrap_or(0)
                    .saturating_mul(10)
                    .saturating_add(digit as usize);
                *slot = Some(next.min(MAX_COUNT));
                return;
            }
        }

        match c {
            'g' => self.prefix = Some(Prefix::G),
            'f' | 'F' | 't' | 'T' => {
                self.prefix = Some(Prefix::Find {
                    forward: c == 'f' || c == 't',
                    till: c == 't' || c == 'T',
                });
            }
            'r' if self.mode == Mode::Normal && self.op.is_none() => {
                self.prefix = Some(Prefix::Replace);
            }
            'i' | 'a' if self.op.is_some() => {
                self.prefix = Some(if c == 'i' {
                    Prefix::Inner
                } else {
                    Prefix::Around
                });
            }
            '/' | '?' => {
                self.prompt = Some(Prompt {
                    forward: c == '/',
                    input: String::new(),
                });
            }
            'd' | 'c' | 'y' => self.operator(b, c, out),
            _ => {
                let count = self.count();
                match self.motion(b, c, count) {
                    Found::Motion(m) => self.apply_motion(b, m, out),
                    Found::Failed => self.reset_pending(),
                    Found::NotAMotion if self.op.is_some() => self.reset_pending(),
                    Found::NotAMotion => self.command(b, c, count, out),
                }
            }
        }
    }

    fn operator(&mut self, b: &mut Buf, c: char, out: &mut Outcome) {
        let op = match c {
            'd' => Op::Delete,
            'c' => Op::Change,
            _ => Op::Yank,
        };
        if self.mode != Mode::Normal {
            self.visual_op(b, op, out);
            return;
        }
        match self.op {
            None => self.op = Some(op),
            Some(pending) if pending == op => {
                let n = self.count().unwrap_or(1);
                self.reset_pending();
                self.lines_op(b, op, n, out);
            }
            Some(_) => self.reset_pending(),
        }
    }

    fn lines_op(&mut self, b: &mut Buf, op: Op, n: usize, out: &mut Outcome) {
        let line = b.line_index(self.cursor);
        let last = b.line_count() - 1;
        let span = lines_span(b, line, (line + n - 1).min(last));
        self.run_op(b, op, span, out);
    }

    fn resolve_prefix(&mut self, b: &mut Buf, prefix: Prefix, c: char, out: &mut Outcome) {
        match prefix {
            Prefix::G if c == 'g' => {
                let last = b.line_count() - 1;
                let line = self.count().map_or(0, |n| n - 1).min(last);
                let target = b.first_nonblank(b.line_start_of(line));
                self.apply_motion(
                    b,
                    Motion {
                        target,
                        kind: Kind::Linewise,
                        goal: None,
                    },
                    out,
                );
            }
            Prefix::Find { forward, till } => {
                self.last_find = Some(FindState {
                    ch: c,
                    forward,
                    till,
                });
                let n = self.count().unwrap_or(1);
                match find_target(b, self.cursor, c, forward, till, n, false) {
                    Some(m) => self.apply_motion(b, m, out),
                    None => self.reset_pending(),
                }
            }
            Prefix::Replace => self.replace(b, c, out),
            Prefix::Inner | Prefix::Around => {
                let span = matches!(c, 'w' | 'W')
                    .then(|| word_object(b, self.cursor, prefix == Prefix::Inner, c == 'W'))
                    .flatten();
                let op = self.op;
                self.reset_pending();
                if let (Some(span), Some(op)) = (span, op) {
                    self.run_op(b, op, span, out);
                }
            }
            Prefix::G => self.reset_pending(),
        }
    }

    fn motion(&mut self, b: &Buf, c: char, count: Option<usize>) -> Found {
        let cur = self.cursor;
        let n = count.unwrap_or(1);
        let (ls, le) = (b.line_start(cur), b.line_end(cur));
        let exclusive = |target| {
            Found::Motion(Motion {
                target,
                kind: Kind::Exclusive,
                goal: None,
            })
        };
        match c {
            'h' => exclusive(cur.saturating_sub(n).max(ls)),
            'l' => exclusive((cur + n).min(le)),
            'j' | 'k' => {
                let line = b.line_index(cur);
                let last = b.line_count() - 1;
                let to = if c == 'j' {
                    (line + n).min(last)
                } else {
                    line.saturating_sub(n)
                };
                if to == line {
                    return Found::Failed;
                }
                let goal = self.goal.unwrap_or(cur - ls);
                let start = b.line_start_of(to);
                let width = b.line_end(start) - start;
                Found::Motion(Motion {
                    target: start + goal.min(width),
                    kind: Kind::Linewise,
                    goal: Some(goal),
                })
            }
            // `cw` stops at the end of the word like `ce`, rather than eating the gap after it.
            'w' | 'W'
                if self.op == Some(Op::Change)
                    && cur < b.len()
                    && class(b.chars[cur], c == 'W') != Class::Space =>
            {
                let big = c == 'W';
                let mut t = run_end(b, cur, big);
                for _ in 1..n {
                    t = next_word_end(b, t, big);
                }
                Found::Motion(Motion {
                    target: t,
                    kind: Kind::Inclusive,
                    goal: None,
                })
            }
            'w' | 'W' => {
                let mut t = cur;
                for i in 0..n {
                    let next = next_word_start(b, t, c == 'W');
                    if next == t {
                        break;
                    }
                    // The last word of a line doesn't swallow the line break for operators.
                    if self.op.is_some() && i + 1 == n && b.line_index(next) > b.line_index(t) {
                        t = b.line_end(t);
                        break;
                    }
                    t = next;
                }
                exclusive(t)
            }
            'b' | 'B' => {
                let mut t = cur;
                for _ in 0..n {
                    let prev = prev_word_start(b, t, c == 'B');
                    if prev == t {
                        break;
                    }
                    t = prev;
                }
                exclusive(t)
            }
            'e' | 'E' => {
                let mut t = cur;
                for _ in 0..n {
                    let next = next_word_end(b, t, c == 'E');
                    if next == t {
                        break;
                    }
                    t = next;
                }
                Found::Motion(Motion {
                    target: t,
                    kind: Kind::Inclusive,
                    goal: None,
                })
            }
            '0' => exclusive(ls),
            '^' => exclusive(b.first_nonblank(cur)),
            '$' => {
                let last = b.line_count() - 1;
                let line = (b.line_index(cur) + n - 1).min(last);
                let start = b.line_start_of(line);
                let end = b.line_end(start);
                let (target, kind) = if end > start {
                    (end - 1, Kind::Inclusive)
                } else {
                    (start, Kind::Exclusive)
                };
                Found::Motion(Motion {
                    target,
                    kind,
                    goal: Some(usize::MAX),
                })
            }
            'G' => {
                let last = b.line_count() - 1;
                let line = count.map_or(last, |n| (n - 1).min(last));
                Found::Motion(Motion {
                    target: b.first_nonblank(b.line_start_of(line)),
                    kind: Kind::Linewise,
                    goal: None,
                })
            }
            '{' | '}' => exclusive(paragraph_target(b, cur, c == '}', n)),
            ';' | ',' => {
                let Some(last) = self.last_find else {
                    return Found::Failed;
                };
                let forward = if c == ';' {
                    last.forward
                } else {
                    !last.forward
                };
                match find_target(b, cur, last.ch, forward, last.till, n, true) {
                    Some(m) => Found::Motion(m),
                    None => Found::Failed,
                }
            }
            'n' | 'N' => {
                let Some(search) = &self.search else {
                    self.message = Some("E35: No previous regular expression".into());
                    return Found::Failed;
                };
                let forward = search.forward == (c == 'n');
                self.highlight = true;
                self.search_motion(b, forward, n, cur)
            }
            '*' | '#' => {
                let Some((start, end)) = word_under(b, cur) else {
                    return Found::Failed;
                };
                self.search = Some(SearchState {
                    pattern: b.text(start..end),
                    forward: c == '*',
                    whole_word: true,
                });
                self.highlight = true;
                self.search_motion(b, c == '*', n, start)
            }
            _ => Found::NotAMotion,
        }
    }

    fn search_motion(&mut self, b: &Buf, forward: bool, count: usize, from: usize) -> Found {
        let Some(search) = &self.search else {
            return Found::Failed;
        };
        let Some(query) = Query::new(&search.pattern, search.whole_word) else {
            return Found::Failed;
        };
        let mut at = from;
        for _ in 0..count.min(MAX_SEARCH_REPEAT) {
            match query.next(&b.chars, at, forward) {
                Some(found) => at = found,
                None => {
                    self.message = Some(format!("E486: Pattern not found: {}", search.pattern));
                    return Found::Failed;
                }
            }
        }
        Found::Motion(Motion {
            target: at,
            kind: Kind::Exclusive,
            goal: None,
        })
    }

    fn apply_motion(&mut self, b: &mut Buf, m: Motion, out: &mut Outcome) {
        match self.op {
            Some(op) => {
                let span = motion_span(b, self.cursor, &m);
                self.reset_pending();
                self.run_op(b, op, span, out);
            }
            None => {
                self.reset_pending();
                self.cursor = m.target;
                self.goal = m.goal;
                self.clamp(b);
            }
        }
    }

    fn run_op(&mut self, b: &mut Buf, op: Op, span: Span, out: &mut Outcome) {
        if span.linewise {
            self.run_lines_op(b, op, span, out);
        } else {
            self.run_chars_op(b, op, span, out);
        }
        self.clamp(b);
    }

    fn run_chars_op(&mut self, b: &mut Buf, op: Op, span: Span, out: &mut Outcome) {
        let empty = span.start >= span.end;
        if empty && op != Op::Change {
            return;
        }
        let text = b.text(span.start..span.end.max(span.start));
        match op {
            Op::Yank => {
                self.register = Register {
                    text,
                    linewise: false,
                };
                self.cursor = span.start;
            }
            Op::Delete | Op::Change => {
                self.checkpoint(b);
                if !empty {
                    self.register = Register {
                        text,
                        linewise: false,
                    };
                    b.chars.drain(span.start..span.end);
                    out.changed = true;
                }
                self.cursor = span.start;
                if op == Op::Change {
                    self.enter_insert();
                }
            }
        }
    }

    fn run_lines_op(&mut self, b: &mut Buf, op: Op, span: Span, out: &mut Outcome) {
        let first_line = b.line_index(span.start);
        let mut text = b.text(span.start..span.end);
        text.push('\n');
        let register = Register {
            text,
            linewise: true,
        };
        match op {
            Op::Yank => {
                let col = self.cursor - b.line_start(self.cursor);
                let width = b.line_end(span.start) - span.start;
                self.register = register;
                self.cursor = span.start + col.min(width);
            }
            Op::Delete => {
                self.checkpoint(b);
                self.register = register;
                let n = b.len();
                let (from, to) = if span.end < n {
                    (span.start, span.end + 1)
                } else if span.start > 0 {
                    (span.start - 1, span.end)
                } else {
                    (0, n)
                };
                b.chars.drain(from..to);
                out.changed = true;
                let line = first_line.min(b.line_count() - 1);
                self.cursor = b.first_nonblank(b.line_start_of(line));
            }
            Op::Change => {
                self.checkpoint(b);
                self.register = register;
                b.chars.drain(span.start..span.end);
                out.changed = true;
                self.cursor = span.start;
                self.enter_insert();
            }
        }
    }

    fn command(&mut self, b: &mut Buf, c: char, count: Option<usize>, out: &mut Outcome) {
        self.reset_pending();
        if self.mode != Mode::Normal {
            self.visual_command(b, c, out);
            return;
        }
        let n = count.unwrap_or(1);
        let cur = self.cursor;
        let (ls, le) = (b.line_start(cur), b.line_end(cur));
        let forward = Motion {
            target: (cur + n).min(le),
            kind: Kind::Exclusive,
            goal: None,
        };
        match c {
            'x' => self.shortcut(b, Op::Delete, forward, out),
            's' => self.shortcut(b, Op::Change, forward, out),
            'X' => {
                let back = Motion {
                    target: cur.saturating_sub(n).max(ls),
                    ..forward
                };
                self.shortcut(b, Op::Delete, back, out);
            }
            'D' | 'C' => {
                if let Found::Motion(m) = self.motion(b, '$', count) {
                    let op = if c == 'D' { Op::Delete } else { Op::Change };
                    self.shortcut(b, op, m, out);
                }
            }
            'S' => self.lines_op(b, Op::Change, n, out),
            'Y' => self.lines_op(b, Op::Yank, n, out),
            'p' | 'P' => self.put(b, c == 'p', n, out),
            'u' => self.step_history(b, n, true, out),
            'J' => self.join(b, n, out),
            '~' => self.tilde(b, n, out),
            'i' => {
                self.checkpoint(b);
                self.enter_insert();
            }
            'a' => {
                self.checkpoint(b);
                if cur < le {
                    self.cursor += 1;
                }
                self.enter_insert();
            }
            'I' => {
                self.checkpoint(b);
                self.cursor = b.first_nonblank(cur);
                self.enter_insert();
            }
            'A' => {
                self.checkpoint(b);
                self.cursor = le;
                self.enter_insert();
            }
            'o' => {
                self.checkpoint(b);
                b.chars.insert(le, '\n');
                self.cursor = le + 1;
                out.changed = true;
                self.enter_insert();
            }
            'O' => {
                self.checkpoint(b);
                b.chars.insert(ls, '\n');
                self.cursor = ls;
                out.changed = true;
                self.enter_insert();
            }
            'v' => {
                self.anchor = cur;
                self.mode = Mode::Visual;
            }
            'V' => {
                self.anchor = cur;
                self.mode = Mode::VisualLine;
            }
            _ => {}
        }
    }

    fn shortcut(&mut self, b: &mut Buf, op: Op, m: Motion, out: &mut Outcome) {
        let span = motion_span(b, self.cursor, &m);
        self.run_op(b, op, span, out);
    }

    fn visual_range(&self, b: &Buf) -> Span {
        let (lo, hi) = (self.anchor.min(self.cursor), self.anchor.max(self.cursor));
        if self.mode == Mode::VisualLine {
            lines_span(b, b.line_index(lo), b.line_index(hi))
        } else {
            Span {
                start: lo,
                end: (hi + 1).min(b.len()),
                linewise: false,
            }
        }
    }

    fn visual_op(&mut self, b: &mut Buf, op: Op, out: &mut Outcome) {
        let span = self.visual_range(b);
        self.mode = Mode::Normal;
        self.reset_pending();
        self.run_op(b, op, span, out);
    }

    fn visual_command(&mut self, b: &mut Buf, c: char, out: &mut Outcome) {
        match c {
            'v' | 'V' => {
                let target = if c == 'v' {
                    Mode::Visual
                } else {
                    Mode::VisualLine
                };
                self.mode = if self.mode == target {
                    Mode::Normal
                } else {
                    target
                };
                self.clamp(b);
            }
            'o' | 'O' => std::mem::swap(&mut self.anchor, &mut self.cursor),
            'x' => self.visual_op(b, Op::Delete, out),
            's' => self.visual_op(b, Op::Change, out),
            'D' | 'X' | 'C' | 'S' | 'R' | 'Y' => {
                self.mode = Mode::VisualLine;
                let op = match c {
                    'D' | 'X' => Op::Delete,
                    'Y' => Op::Yank,
                    _ => Op::Change,
                };
                self.visual_op(b, op, out);
            }
            'p' | 'P' => self.visual_put(b, out),
            _ => {}
        }
    }

    fn put(&mut self, b: &mut Buf, after: bool, count: usize, out: &mut Outcome) {
        if self.register.text.is_empty() {
            return;
        }
        self.checkpoint(b);
        let register = self.register.clone();
        self.put_register(b, &register, after, count, out);
    }

    fn put_register(
        &mut self,
        b: &mut Buf,
        register: &Register,
        after: bool,
        count: usize,
        out: &mut Outcome,
    ) {
        let text: Vec<char> = register.text.repeat(count).chars().collect();
        let (ls, le) = (b.line_start(self.cursor), b.line_end(self.cursor));
        out.changed = true;
        if register.linewise {
            let at = if !after {
                ls
            } else if le < b.len() {
                le + 1
            } else if ls == le {
                le
            } else {
                // Last line has no trailing newline to paste after.
                let mut lines = vec!['\n'];
                lines.extend_from_slice(&text[..text.len() - 1]);
                b.chars.splice(le..le, lines);
                self.cursor = b.first_nonblank(le + 1);
                return;
            };
            b.chars.splice(at..at, text);
            self.cursor = b.first_nonblank(at);
        } else {
            let at = if after && cursor_on_char(b, self.cursor) {
                self.cursor + 1
            } else {
                self.cursor
            };
            let width = text.len();
            b.chars.splice(at..at, text);
            self.cursor = at + width - 1;
        }
    }

    fn visual_put(&mut self, b: &mut Buf, out: &mut Outcome) {
        let register = self.register.clone();
        let linewise = self.mode == Mode::VisualLine;
        if register.text.is_empty() || register.linewise != linewise {
            self.mode = Mode::Normal;
            self.message = Some("Can't paste this register over that selection".into());
            return;
        }
        let span = self.visual_range(b);
        let reached_end = span.end >= b.len();
        self.mode = Mode::Normal;
        self.reset_pending();
        self.run_op(b, Op::Delete, span, out);
        if linewise {
            self.put_register(b, &register, reached_end && span.start > 0, 1, out);
        } else {
            b.chars
                .splice(span.start..span.start, register.text.chars());
            self.cursor = span.start + register.text.chars().count() - 1;
        }
        self.clamp(b);
    }

    fn step_history(&mut self, b: &mut Buf, count: usize, undo: bool, out: &mut Outcome) {
        for _ in 0..count {
            let popped = if undo {
                self.undo.pop()
            } else {
                self.redo.pop()
            };
            let Some(snapshot) = popped else {
                self.message = Some(
                    if undo {
                        "Already at oldest change"
                    } else {
                        "Already at newest change"
                    }
                    .into(),
                );
                break;
            };
            let current = Snapshot {
                chars: std::mem::replace(&mut b.chars, snapshot.chars),
                cursor: self.cursor,
            };
            if undo {
                self.redo.push(current);
            } else {
                self.undo.push(current);
            }
            self.cursor = snapshot.cursor;
            out.changed = true;
        }
        self.clamp(b);
    }

    fn join(&mut self, b: &mut Buf, count: usize, out: &mut Outcome) {
        self.checkpoint(b);
        let mut joined = false;
        for _ in 1..count.max(2) {
            let le = b.line_end(self.cursor);
            if le >= b.len() {
                break;
            }
            let mut next = le + 1;
            while next < b.len() && matches!(b.chars[next], ' ' | '\t') {
                next += 1;
            }
            let current_blank = le == b.line_start(le);
            let ends_blank = le > 0 && matches!(b.chars[le - 1], ' ' | '\t');
            let next_closes = next >= b.len() || matches!(b.chars[next], '\n' | ')');
            let separator = !(current_blank || ends_blank || next_closes);
            b.chars.splice(le..next, separator.then_some(' '));
            self.cursor = le;
            joined = true;
        }
        if joined {
            out.changed = true;
        } else {
            self.undo.pop();
        }
        self.clamp(b);
    }

    fn tilde(&mut self, b: &mut Buf, count: usize, out: &mut Outcome) {
        let le = b.line_end(self.cursor);
        if self.cursor >= le {
            return;
        }
        self.checkpoint(b);
        let end = (self.cursor + count).min(le);
        for i in self.cursor..end {
            b.chars[i] = toggle_case(b.chars[i]);
        }
        out.changed = true;
        self.cursor = end.min(le - 1);
    }

    fn replace(&mut self, b: &mut Buf, c: char, out: &mut Outcome) {
        let n = self.count().unwrap_or(1);
        self.reset_pending();
        if self.cursor + n > b.line_end(self.cursor) {
            return;
        }
        self.checkpoint(b);
        for i in 0..n {
            b.chars[self.cursor + i] = c;
        }
        self.cursor += n - 1;
        out.changed = true;
    }

    fn ctrl(&mut self, b: &mut Buf, c: char, page: usize, out: &mut Outcome) {
        let n = self.count().unwrap_or(1);
        self.reset_pending();
        let half = (page / 2).max(1);
        let (lines, down) = match c {
            'r' if self.mode == Mode::Normal => {
                self.step_history(b, n, false, out);
                return;
            }
            'd' => (half, true),
            'u' => (half, false),
            'f' => (page.max(1), true),
            'b' => (page.max(1), false),
            _ => return,
        };
        let line = b.line_index(self.cursor);
        let last = b.line_count() - 1;
        let delta = lines.saturating_mul(n);
        let to = if down {
            line.saturating_add(delta).min(last)
        } else {
            line.saturating_sub(delta)
        };
        self.cursor = b.first_nonblank(b.line_start_of(to));
        self.goal = None;
        self.clamp(b);
    }

    fn prompt_input(&mut self, b: &mut Buf, input: Input, out: &mut Outcome) {
        let Some(prompt) = self.prompt.as_mut() else {
            return;
        };
        match input {
            Input::Char(c) => prompt.input.push(c),
            Input::Backspace => {
                if prompt.input.pop().is_none() {
                    self.prompt = None;
                    self.reset_pending();
                }
            }
            Input::Esc => {
                self.prompt = None;
                self.reset_pending();
            }
            Input::Enter => self.finish_prompt(b, out),
            _ => {}
        }
    }

    fn finish_prompt(&mut self, b: &mut Buf, out: &mut Outcome) {
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        // An empty prompt reuses the previous pattern, as in vim.
        let pattern = if prompt.input.is_empty() {
            self.search.as_ref().map(|s| s.pattern.clone())
        } else {
            Some(prompt.input)
        };
        let Some(pattern) = pattern else {
            self.message = Some("E35: No previous regular expression".into());
            self.reset_pending();
            return;
        };
        self.search = Some(SearchState {
            pattern,
            forward: prompt.forward,
            whole_word: false,
        });
        self.highlight = true;
        let n = self.count().unwrap_or(1);
        match self.search_motion(b, prompt.forward, n, self.cursor) {
            Found::Motion(m) => self.apply_motion(b, m, out),
            _ => self.reset_pending(),
        }
    }
}

fn cursor_on_char(b: &Buf, cursor: usize) -> bool {
    cursor < b.len() && b.chars[cursor] != '\n'
}

#[cfg(test)]
mod tests {
    use super::*;

    const ESC: char = '\u{1b}';
    const CTRL_R: char = '\u{12}';

    struct Sim {
        vim: Vim,
        text: String,
        sel: (usize, usize),
    }

    impl Sim {
        fn new(text: &str, cursor: usize) -> Self {
            Self {
                vim: Vim::default(),
                text: text.into(),
                sel: (cursor, cursor),
            }
        }

        /// Types `keys`, doing for insert mode what the text widget would.
        fn keys(&mut self, keys: &str) -> &mut Self {
            for ch in keys.chars() {
                let input = match ch {
                    ESC => Input::Esc,
                    '\n' => Input::Enter,
                    CTRL_R => Input::Ctrl('r'),
                    c => Input::Char(c),
                };
                if self.vim.mode() == Mode::Insert && input != Input::Esc {
                    let at = self
                        .text
                        .char_indices()
                        .nth(self.sel.0)
                        .map_or(self.text.len(), |(i, _)| i);
                    self.text
                        .insert(at, if input == Input::Enter { '\n' } else { ch });
                    self.sel = (self.sel.0 + 1, self.sel.0 + 1);
                    self.vim.process(&mut self.text, self.sel, &[], 20);
                } else {
                    let out = self.vim.process(&mut self.text, self.sel, &[input], 20);
                    if let Some(sel) = out.selection {
                        self.sel = sel;
                    }
                }
            }
            self
        }
    }

    fn run(text: &str, cursor: usize, keys: &str) -> (String, usize) {
        let mut sim = Sim::new(text, cursor);
        sim.keys(keys);
        (sim.text, sim.vim.cursor())
    }

    fn after(text: &str, cursor: usize, keys: &str) -> String {
        run(text, cursor, keys).0
    }

    fn cursor_after(text: &str, cursor: usize, keys: &str) -> usize {
        run(text, cursor, keys).1
    }

    #[test]
    fn x_deletes_and_clamps_to_last_char() {
        assert_eq!(run("abc", 0, "x"), ("bc".into(), 0));
        assert_eq!(run("abc", 2, "x"), ("ab".into(), 1));
        assert_eq!(after("abcde", 0, "3x"), "de");
    }

    #[test]
    fn x_on_empty_line_does_nothing() {
        assert_eq!(after("a\n\nb", 2, "x"), "a\n\nb");
    }

    #[test]
    fn dw_deletes_word_and_keeps_line_break() {
        assert_eq!(after("foo bar baz", 0, "dw"), "bar baz");
        assert_eq!(after("foo\nbar", 0, "dw"), "\nbar");
        assert_eq!(after("a b c d", 0, "2dw"), "c d");
        assert_eq!(after("a b c d", 0, "d2w"), "c d");
    }

    #[test]
    fn dd_deletes_lines() {
        assert_eq!(run("a\nb\nc", 2, "dd"), ("a\nc".into(), 2));
        assert_eq!(run("a\nb", 2, "dd"), ("a".into(), 0));
        assert_eq!(after("a\nb\nc\nd", 0, "2dd"), "c\nd");
        assert_eq!(after("a", 0, "dd"), "");
    }

    #[test]
    fn yank_and_put_lines() {
        assert_eq!(run("a\nb", 0, "yyp"), ("a\na\nb".into(), 2));
        assert_eq!(after("a\nb", 0, "yyP"), "a\na\nb");
        assert_eq!(after("a\nb", 2, "yyp"), "a\nb\nb");
        assert_eq!(after("a", 0, "yyp"), "a\na");
    }

    #[test]
    fn yank_and_put_chars() {
        assert_eq!(run("ab", 0, "xp"), ("ba".into(), 1));
        assert_eq!(after("ab", 0, "ylp"), "aab");
        assert_eq!(after("ab", 0, "yl3p"), "aaaab");
    }

    #[test]
    fn change_word_and_insert() {
        assert_eq!(run("foo bar", 0, "cwxy\u{1b}"), ("xy bar".into(), 1));
        assert_eq!(after("foo bar", 0, "cwX\u{1b}"), "X bar");
    }

    #[test]
    fn change_word_on_last_char_changes_only_it() {
        assert_eq!(after("ab cd", 1, "cwX\u{1b}"), "aX cd");
    }

    #[test]
    fn text_objects() {
        assert_eq!(run("foo bar", 5, "ciwX\u{1b}"), ("foo X".into(), 4));
        assert_eq!(run("foo bar baz", 4, "daw"), ("foo baz".into(), 4));
        assert_eq!(after("foo bar", 5, "daw"), "foo");
        assert_eq!(after("foo bar", 1, "diw"), " bar");
    }

    #[test]
    fn undo_and_redo() {
        assert_eq!(after("abc", 0, "xu"), "abc");
        assert_eq!(after("abc", 0, "xu\u{12}"), "bc");
        assert_eq!(after("abc", 0, "xxuu"), "abc");
    }

    #[test]
    fn whole_insert_is_one_undo_step() {
        assert_eq!(after("", 0, "ihello\u{1b}u"), "");
    }

    #[test]
    fn empty_insert_leaves_no_undo_step() {
        assert_eq!(after("ab", 0, "xi\u{1b}u"), "ab");
    }

    #[test]
    fn open_line_commands() {
        assert_eq!(run("a", 0, "ob\u{1b}"), ("a\nb".into(), 2));
        assert_eq!(after("a", 0, "Ob\u{1b}"), "b\na");
        assert_eq!(run("ab", 0, "Ac\u{1b}"), ("abc".into(), 2));
        assert_eq!(after("  ab", 3, "Ix\u{1b}"), "  xab");
    }

    #[test]
    fn insert_escape_steps_back_but_not_past_line_start() {
        assert_eq!(cursor_after("ab", 1, "i\u{1b}"), 0);
        assert_eq!(cursor_after("ab", 0, "i\u{1b}"), 0);
        assert_eq!(cursor_after("ab", 0, "a\u{1b}"), 0);
    }

    #[test]
    fn shortcuts_d_and_c() {
        assert_eq!(run("hello world", 5, "D"), ("hello".into(), 4));
        assert_eq!(after("hello world", 5, "CX\u{1b}"), "helloX");
        assert_eq!(after("abc", 0, "sX\u{1b}"), "Xbc");
        assert_eq!(after("a\nb", 0, "ccX\u{1b}"), "X\nb");
        assert_eq!(after("a\nb", 0, "SX\u{1b}"), "X\nb");
    }

    #[test]
    fn join_lines() {
        assert_eq!(run("a\nb", 0, "J"), ("a b".into(), 1));
        assert_eq!(after("a\n  b", 0, "J"), "a b");
        assert_eq!(after("a\nb\nc", 0, "3J"), "a b c");
        assert_eq!(after("a", 0, "Ju"), "a");
    }

    #[test]
    fn replace_and_tilde() {
        assert_eq!(run("abc", 0, "rx"), ("xbc".into(), 0));
        assert_eq!(run("abc", 0, "2rx"), ("xxc".into(), 1));
        assert_eq!(after("ab", 1, "3rx"), "ab");
        assert_eq!(run("ab", 0, "~~"), ("AB".into(), 1));
    }

    #[test]
    fn find_motions() {
        assert_eq!(after("abc-d", 0, "dt-"), "-d");
        assert_eq!(after("abc-d", 0, "df-"), "d");
        assert_eq!(cursor_after("a-b-c", 0, "f-;"), 3);
        assert_eq!(cursor_after("a-b-c", 0, "f-;,"), 1);
        assert_eq!(cursor_after("a-b-c", 0, "t-;"), 2);
        assert_eq!(cursor_after("a-b-c", 4, "F-"), 3);
    }

    #[test]
    fn word_motions() {
        assert_eq!(cursor_after("foo bar", 0, "w"), 4);
        assert_eq!(cursor_after("foo bar", 0, "e"), 2);
        assert_eq!(cursor_after("foo bar", 6, "b"), 4);
        assert_eq!(cursor_after("foo.bar", 0, "w"), 3);
        assert_eq!(cursor_after("foo.bar baz", 0, "W"), 8);
        assert_eq!(cursor_after("a\n\nb", 0, "w"), 2);
    }

    #[test]
    fn line_and_file_motions() {
        assert_eq!(cursor_after("a\nb\nc", 0, "G"), 4);
        assert_eq!(cursor_after("a\nb\nc", 4, "gg"), 0);
        assert_eq!(cursor_after("a\nb\nc", 0, "2G"), 2);
        assert_eq!(cursor_after("  ab", 3, "^"), 2);
        assert_eq!(cursor_after("abc", 1, "$"), 2);
        assert_eq!(cursor_after("abc", 1, "0"), 0);
    }

    #[test]
    fn paragraph_motions() {
        assert_eq!(cursor_after("a\nb\n\nc", 0, "}"), 4);
        assert_eq!(cursor_after("a\n\nb\nc", 5, "{"), 2);
        assert_eq!(after("a\nb\n\nc", 0, "d}"), "\nc");
    }

    #[test]
    fn vertical_motion_keeps_goal_column() {
        assert_eq!(cursor_after("abcd\nx\nabcd", 3, "jj"), 10);
        assert_eq!(cursor_after("abc\nabcdef", 0, "$j"), 9);
        assert_eq!(cursor_after("a\nb", 2, "j"), 2);
    }

    #[test]
    fn arrows_move_like_hjkl() {
        let mut sim = Sim::new("ab\ncd", 0);
        for input in [Input::Right, Input::Down, Input::Left, Input::Up] {
            let out = sim.vim.process(&mut sim.text, sim.sel, &[input], 20);
            sim.sel = out.selection.unwrap();
        }
        assert_eq!(sim.vim.cursor(), 0);
    }

    #[test]
    fn visual_mode_operators() {
        assert_eq!(after("hello world", 0, "vlld"), "lo world");
        assert_eq!(after("hello", 0, "vly$p"), "hellohe");
        assert_eq!(after("a\nb\nc", 2, "Vd"), "a\nc");
        assert_eq!(after("hello", 1, "vlcX\u{1b}"), "hXlo");
        assert_eq!(after("abc", 0, "vlox"), "c");
    }

    #[test]
    fn visual_selection_includes_char_under_cursor() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("vl");
        assert_eq!(sim.sel, (2, 0));
        sim.keys("o");
        assert_eq!(sim.sel, (0, 2));
    }

    #[test]
    fn visual_line_selects_whole_lines() {
        let mut sim = Sim::new("ab\ncd\nef", 0);
        sim.keys("Vj");
        assert_eq!(sim.sel, (6, 0));
    }

    #[test]
    fn visual_put_replaces_selection() {
        assert_eq!(after("ab cd", 0, "yiwwviwp"), "ab ab");
        assert_eq!(after("a\nb\nc", 0, "yyjVp"), "a\na\nc");
    }

    #[test]
    fn visual_escape_returns_to_normal() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("vl\u{1b}");
        assert_eq!(sim.vim.mode(), Mode::Normal);
        assert_eq!(sim.sel, (1, 1));
    }

    #[test]
    fn mouse_selection_enters_visual_mode() {
        let mut vim = Vim::default();
        let mut text = String::from("hello world");
        vim.process(&mut text, (0, 0), &[], 20);
        let out = vim.process(&mut text, (5, 2), &[], 20);
        assert_eq!(vim.mode(), Mode::Visual);
        assert_eq!(out.selection, None);
    }

    #[test]
    fn mouse_click_past_line_end_is_clamped() {
        let mut vim = Vim::default();
        let mut text = String::from("abc\nd");
        let out = vim.process(&mut text, (3, 3), &[], 20);
        assert_eq!(out.selection, Some((2, 2)));
    }

    #[test]
    fn search_forward_and_repeat() {
        assert_eq!(cursor_after("foo bar foo", 0, "/foo\n"), 8);
        assert_eq!(cursor_after("foo bar foo", 0, "/foo\nn"), 0);
        assert_eq!(cursor_after("foo bar foo", 0, "/foo\nN"), 0);
        assert_eq!(cursor_after("foo bar foo", 8, "?foo\n"), 0);
        assert_eq!(cursor_after("foo bar foo", 0, "?foo\nn"), 0);
        assert_eq!(cursor_after("a b a b a", 0, "/a\nn"), 8);
        assert_eq!(cursor_after("a b a b a", 0, "/a\n2n"), 0);
    }

    #[test]
    fn empty_search_reuses_previous_pattern() {
        assert_eq!(cursor_after("a x a x a", 0, "/a\n/\n"), 8);
    }

    #[test]
    fn search_uses_smartcase() {
        assert_eq!(cursor_after("Foo foo", 0, "/foo\n"), 4);
        assert_eq!(cursor_after("Foo foo Foo", 4, "/Foo\n"), 8);
    }

    #[test]
    fn star_searches_whole_word() {
        assert_eq!(cursor_after("foo foobar foo", 0, "*"), 11);
        assert_eq!(cursor_after("foo foobar foo", 0, "**"), 0);
        assert_eq!(cursor_after("foo bar foo", 8, "#"), 0);
    }

    #[test]
    fn failed_search_reports_and_stays_put() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("/zzz\n");
        assert_eq!(sim.vim.cursor(), 0);
        assert_eq!(sim.vim.message(), Some("E486: Pattern not found: zzz"));
        sim.keys("l");
        assert_eq!(sim.vim.message(), None);
    }

    #[test]
    fn n_without_prior_search_reports() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("n");
        assert_eq!(
            sim.vim.message(),
            Some("E35: No previous regular expression")
        );
    }

    #[test]
    fn search_as_operator_motion() {
        assert_eq!(after("foo bar", 0, "d/bar\n"), "bar");
        assert_eq!(after("foo bar", 4, "d?foo\n"), "bar");
    }

    #[test]
    fn prompt_editing_and_cancel() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("/ab");
        assert_eq!(sim.vim.prompt_line().as_deref(), Some("/ab|"));
        sim.keys("\u{1b}");
        assert_eq!(sim.vim.prompt_line(), None);
        assert_eq!(sim.vim.cursor(), 0);

        sim.vim.process(
            &mut sim.text,
            sim.sel,
            &[
                Input::Char('/'),
                Input::Char('x'),
                Input::Backspace,
                Input::Backspace,
            ],
            20,
        );
        assert_eq!(sim.vim.prompt_line(), None);
    }

    #[test]
    fn search_inside_visual_mode_extends_selection() {
        let mut sim = Sim::new("a b c", 0);
        sim.keys("v/c\n");
        assert_eq!(sim.vim.mode(), Mode::Visual);
        assert_eq!(sim.sel, (5, 0));
    }

    #[test]
    fn escape_clears_search_highlight() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("/b\n");
        assert!(sim.vim.highlight().is_some());
        sim.keys("\u{1b}");
        assert!(sim.vim.highlight().is_none());
    }

    #[test]
    fn prompt_highlights_live_input() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("/b");
        assert!(sim.vim.highlight().is_some());
    }

    #[test]
    fn pending_shows_partial_command() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("2d");
        assert_eq!(sim.vim.pending(), "2d");
        sim.keys("\u{1b}");
        assert_eq!(sim.vim.pending(), "");
    }

    #[test]
    fn half_page_scroll_moves_by_lines() {
        let text = "1\n2\n3\n4\n5\n6\n7\n8\n9";
        let mut sim = Sim::new(text, 0);
        let out = sim
            .vim
            .process(&mut sim.text, sim.sel, &[Input::Ctrl('d')], 4);
        assert_eq!(out.selection, Some((4, 4)));
    }

    #[test]
    fn reset_keeps_register_only() {
        let mut sim = Sim::new("abc", 0);
        sim.keys("xi");
        sim.vim.reset();
        assert_eq!(sim.vim.mode(), Mode::Normal);
        assert_eq!(sim.vim.register.text, "a");
        assert!(sim.vim.undo.is_empty());
    }

    #[test]
    fn unicode_is_handled_by_char_not_byte() {
        assert_eq!(after("héllo wörld", 0, "dw"), "wörld");
        assert_eq!(after("日本語 text", 0, "x"), "本語 text");
    }

    #[test]
    fn empty_buffer_is_safe() {
        for keys in [
            "x", "dd", "p", "u", "J", "w", "b", "e", "$", "G", "}", "{", "vd", "/a\n", "*",
        ] {
            let _ = after("", 0, keys);
        }
    }
}
