# deezmarkdown

Minimal markdown editor: raw text on the left, live preview on the right.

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

- Plain binary: no `.app` bundle, Dock icon or `.md` file association.
- Dark theme only.

## Layout

- `src/document.rs`: file-backed text + dirty tracking
- `src/app.rs`: window, shortcuts, dialogs
- `src/theme.rs`: colors and fonts
- `src/ui/`: editor, preview, status bar panes
