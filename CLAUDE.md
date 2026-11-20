# deezmarkdown

- Rust + eframe/egui 0.35 markdown editor with a single live-preview pane.
- Usage, layout and limitations: [README.md](README.md)

## Commands

- `make` lists targets.
- `make check` runs fmt, clippy (`-D warnings`) and tests; run before committing.
- `make run FILE=x.md` runs the debug build.

## Gotchas

- OS screen capture is blocked here, but the app can capture itself.
  - `make shot FILE=x.md OUT=/tmp/claude/shot.png` saves a PNG, then view it with Read.
  - It uses `--screenshot` (`src/screenshot.rs`), which reads back egui's own framebuffer.
  - Only the initial state is captured; it can't drive keys, vim modes or the cursor yet.
- Live rendering is a `TextEdit` layouter: `src/markdown.rs` (flags) → `src/ui/live_format.rs` (layout).
- The layouter must parse the text it is given, not a cached copy.
  - Text can change mid-frame, so stale byte ranges would panic.
- Hidden syntax is shrunk and made transparent, never removed.
  - Removing it would break cursor and char-index math.
- Code block boxes and the caret are painted in `src/ui/editor.rs`.
  - Egui's own caret is disabled in `src/theme.rs`.
- Egui is pinned to 0.35 by the toolchain (Rust 1.93).
  - Newer egui needs Rust 1.95+.
- `make install` reuses `target/`; `cargo install` would rebuild all dependencies.
- Vim mode is a pure state machine in `src/vim.rs`; `src/ui/editor.rs` feeds it keys.
  - Outside insert mode it owns the cursor and writes it back to the `TextEdit` state.
  - A cursor the widget moved itself (mouse) is adopted on the next frame.
  - Insert mode leaves typing to egui and only watches `Esc`.
  - Events it handles are removed from `ctx.input` so the widget never sees them.
- Tables are aligned by rewriting the text, not by layout tricks.
  - `align_idle_tables` in `src/ui/editor.rs` reformats tables the cursor is outside.
  - It remaps the stored cursor, and runs before vim so vim adopts the new position.
  - `tidy_tables` in `src/app.rs` aligns on load without marking the document dirty.
- The cursor inside any table line reveals the whole table as raw source.
  - `live_format::expand_to_tables` widens the active range.
  - Compare ranges built the same way, or the end-of-frame repaint check loops forever.
- Table cells keep inline syntax visible because hiding it would break column alignment.
