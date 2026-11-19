# deezmarkdown

Minimal markdown editor with a single live pane, in the style of Obsidian and MarkText.

- Markdown renders as you type.
- The line under the cursor shows its raw syntax for editing.

## Usage

```sh
cargo install --path .
deezmarkdown notes.md
```

- A path that doesn't exist yet opens an empty document bound to that path.
- `Cmd+S` saves, `Cmd+Shift+S` saves as, `Cmd+O` opens.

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

- Rendered: headings, bold, italic, strikethrough, inline code, code blocks, links, quotes.
- Not rendered yet: tables, images, task-list checkboxes, rules (shown as raw text).
- Plain binary: no `.app` bundle, Dock icon or `.md` file association.
- Dark theme only.

## Layout

- `src/document.rs`: file-backed text + dirty tracking
- `src/app.rs`: window, shortcuts, dialogs
- `src/theme.rs`: colors and fonts
- `src/markdown.rs`: markdown source to per-run style flags
- `src/ui/live_format.rs`: style flags to egui text layout
- `src/ui/`: editor and status bar
- `assets/fonts/`: bundled Inter (OFL)
