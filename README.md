# deezmarkdown

Minimal markdown editor with a single live pane, in the style of Obsidian and MarkText.

- Markdown renders as you type.
- The line under the cursor shows its raw syntax for editing.
- Vim keybindings are on by default.
- Built with Tauri 2 and CodeMirror 6 for macOS, Windows and Linux.

## Usage

```sh
make setup
make install
deezmarkdown notes.md
deezmarkdown --no-vim notes.md
```

- A path that doesn't exist yet opens an empty document bound to that path.
- `Cmd/Ctrl+S` saves, `Cmd/Ctrl+Shift+S` saves as, `Cmd+O` (`Ctrl+Shift+O` on Windows/Linux) opens.
- Drag a file onto the window to open it.
- `Cmd/Ctrl+Alt+V` toggles vim mode.
- The theme follows the OS light or dark setting.

## Vim mode

- Provided by `@replit/codemirror-vim`.
- Starts in normal mode; `--no-vim` gives a plain editor.
- `:w`, `:q`, `:wq` and `:x` are wired to save and quit.
- `/` search, text objects, `.` repeat, macros and registers come from the library.

## Rendering

- Rendered: headings, bold, italic, strikethrough, inline code, code blocks, links, quotes, lists, task checkboxes, rules, tables.
- Code blocks are syntax highlighted by language.
- Clicking a checkbox toggles it in the source.
- A table shows as a rendered grid until the cursor enters it, then as raw source.
- Clicking a rendered table cell puts the cursor in that cell's source.

## Make targets

- `make` lists all targets.
- `make dev` runs the app with hot reload.
- `make run FILE=notes.md` runs the dev app on a file.
- `make check` runs typecheck, clippy and all tests.

## Build

```sh
make build
```

- Output: `src-tauri/target/release/bundle`
- Needs Node 20+ and Rust 1.93+.
- Linux needs WebKitGTK; see the Tauri prerequisites.

## Limitations

- Images are not rendered; their source stays visible.
- Table source is no longer auto-aligned (the egui version did this).
- No `--help` flag and no `--screenshot` mode; unknown flags are ignored.
- Tables nested in quotes or lists stay as raw source.
- Vim `Ctrl-O` is free on Windows/Linux; Open is `Ctrl+Shift+O` there.
- Links don't open on click yet.
- The app icon is a placeholder.
- Rendering depends on the OS webview, so fonts and spacing differ slightly per platform.

## Layout

- `src/main.ts`: editor setup, open/save flow, app wiring
- `src/livePreview.ts`: syntax tree to hide/style/widget decorations
- `src/tableModel.ts`: table parsing and inline rendering for cells
- `src/vimMode.ts`: vim extension, ex commands, mode label
- `src/bridge.ts`: Tauri calls, with browser fallbacks
- `src/styles.css`: theme and all visual styling
- `src-tauri/src/`: file I/O, launch args, native menu
- `public/fonts/`: bundled Inter (OFL)
