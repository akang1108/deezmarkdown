# deezmarkdown

Minimal markdown editor with a single live pane, in the style of Obsidian and MarkText.

- Markdown renders as you type.
- The line under the cursor shows its raw syntax for editing.
- Vim keybindings are on by default.
- Tables render with a header and row rules, and their source stays column-aligned.

## Usage

```sh
make install
deezmarkdown notes.md
deezmarkdown --no-vim notes.md
```

- A path that doesn't exist yet opens an empty document bound to that path.
- `Cmd+S` saves, `Cmd+Shift+S` saves as, `Cmd+O` opens.

## Vim mode

- Starts in normal mode; `--no-vim` gives a plain editor.
- Motions: `h j k l`, `w b e` (and `W B E`), `0 ^ $`, `gg G`, `{ }`, `f F t T ; ,`, `Ctrl-D/U/F/B`.
- Operators: `d c y` with any motion, doubled (`dd`) for lines, plus `iw`/`aw`.
- Shortcuts: `x X s S D C Y p P J ~ r`.
- Insert: `i a I A o O`; `Esc` or `Ctrl-[` leaves.
- Visual: `v` (characters) and `V` (lines), with `d y c x s p o`.
- Undo and redo: `u` and `Ctrl-R`.
- Counts work everywhere, e.g. `3dw`, `5j`.
- Mouse selections enter visual mode.

### Search

- `/` searches forward, `?` backward; `Enter` confirms, `Esc` cancels.
- `n` and `N` repeat; `*` and `#` search the word under the cursor.
- Matches highlight as you type; `Esc` in normal mode clears them.
- Search is literal text, case-insensitive unless the pattern has an uppercase letter.
- Search works as a motion (`d/foo<Enter>`) and extends a visual selection.

### Not supported

- `:` commands: save with `Cmd+S`.
- `.` repeat, macros, named registers, regex search.
- Text objects other than `iw`/`aw`.
- `gj`/`gk`: `j`/`k` move by logical lines.
- Yanks stay in the editor's own register, not the system clipboard.

## Tables

- A table shows as raw source while the cursor is inside it.
- Leaving it aligns every column to its longest cell, using one space of padding.
- Opening a file aligns its tables in memory only; the file changes when you save.
- Column alignment (`:--`, `:-:`, `--:`) is kept and applied to cell text.
- Tables are left unformatted in three cases:
  - A row has more cells than the header.
  - The delimiter row is invalid.
  - The table is indented or quoted.
- Cell widths use Unicode display width; fonts that render CJK or emoji off-grid can still look ragged.
- Inline syntax inside cells (`**bold**`, links) stays visible so columns keep lining up.

## Make targets

- `make` lists all targets.
- `make run FILE=notes.md` runs the debug build on a file.
- `make check` runs fmt, clippy and tests.

## Build

```sh
cargo build --release
```

- Output: `target/release/deezmarkdown`
- Other targets: `cargo build --release --target <triple>`

## Limitations

- Rendered: headings, bold, italic, strikethrough, inline code, code blocks, links, quotes, tables.
- Not rendered yet: images, task-list checkboxes, rules (shown as raw text).
- Tables wider than the editor column wrap, and then keep visible pipes and lose their column lines.
- Plain binary: no `.app` bundle, Dock icon or `.md` file association.
- Dark theme only.

## Layout

- `src/document.rs`: file-backed text + dirty tracking
- `src/app.rs`: window, shortcuts, dialogs
- `src/theme.rs`: colors and fonts
- `src/markdown.rs`: markdown source to per-run style flags
- `src/vim.rs`: modal editing engine, independent of egui
- `src/search.rs`: literal search with smartcase
- `src/table.rs`: table column alignment and cursor remapping
- `src/ui/live_format.rs`: style flags to egui text layout
- `src/ui/`: editor and status bar
- `assets/fonts/`: bundled Inter (OFL)
