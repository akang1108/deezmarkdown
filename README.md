# deezmarkdown

Minimal markdown editor: raw text on the left, live preview on the right.

## Usage

```sh
cargo install --path .
deezmarkdown notes.md
```

- A path that doesn't exist yet opens an empty document bound to that path.
- `Cmd+S` saves, `Cmd+Shift+S` saves as, `Cmd+O` opens.

## Build

```sh
cargo build --release
```

- Output: `target/release/deezmarkdown`
- Other targets: `cargo build --release --target <triple>`

## Layout

- `src/document.rs`: file-backed text + dirty tracking
- `src/app.rs`: window, shortcuts, dialogs
- `src/theme.rs`: colors and fonts
- `src/ui/`: editor, preview, status bar panes
