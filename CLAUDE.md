# deezmarkdown

- Rust + eframe/egui 0.35 markdown editor with a single live-preview pane.
- Usage, layout and limitations: [README.md](README.md)

## Commands

- `make` lists targets.
- `make check` runs fmt, clippy (`-D warnings`) and tests; run before committing.
- `make run FILE=x.md` runs the debug build.

## Gotchas

- Screenshots are blocked here, so GUI changes can't be verified visually.
  - Verify by launching the release binary and confirming it stays alive.
  - Tell the user what was not seen.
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
