# deezmarkdown

![deezmarkdown icon](src-tauri/icons/128x128.png)

![Typing Markdown, ticking a task, editing a table and using the outline](docs/demo.gif)

Minimal markdown editor with a single live pane, in the style of Obsidian and MarkText.

- Markdown renders as you type.
- The line under the cursor shows its raw syntax for editing.
  - Bullets and checkboxes show theirs only when the cursor is on the marker.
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
- `file://` URLs work in place of paths.
- `Cmd/Ctrl+S` saves, `Cmd/Ctrl+Shift+S` saves as, `Cmd+O` (`Ctrl+Shift+O` on Windows/Linux) opens.
- Drag a file onto the window to open it.
- `Cmd/Ctrl+Alt+V` toggles vim mode.
- `Cmd/Ctrl+Alt+O` or the status bar button toggles the outline.
- `Cmd/Ctrl` with `=`, `-` or `0` zooms in, out or back to normal.
- The theme follows the OS light or dark setting.

## Editing

| Keys (`Cmd/Ctrl` +) | Action        |
| :------------------ | :------------ |
| `B`                 | bold          |
| `I`                 | italic        |
| `E`                 | inline code   |
| `Shift+X`           | strikethrough |
| `K`                 | link          |

- On Windows/Linux these shortcuts are off in vim normal mode.
- `Tab` and `Shift+Tab` move between table cells and realign the table.
  - `Tab` in the last cell adds a row.

## Vim mode

- Provided by `@replit/codemirror-vim`.
- Starts in normal mode; `--no-vim` gives a plain editor.
- `:w`, `:q`, `:wq` and `:x` are wired to save and quit.
- `/` search, text objects, `.` repeat, macros and registers come from the library.

## Rendering

- Rendered: headings, bold, italic, strikethrough, inline code, code blocks, links, quotes, lists, task checkboxes, rules, tables, local images, Mermaid diagrams.
- Code blocks are syntax highlighted by language.
- Clicking a checkbox toggles it in the source.
- A ` ```mermaid ` block shows as a diagram until the cursor enters it.
  - Links and clicks inside diagrams are inactive.
- A table shows as a rendered grid until the cursor enters it, then as raw source.
- Clicking a rendered table cell puts the cursor in that cell's source.
- `Cmd/Ctrl`+click follows a link.
  - Web and mail links open in the default app.
  - Markdown file links open in the editor.
  - `#heading` links jump within the document.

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

- Remote images and other network shares are not loaded.
- Reference-style links and images stay as source.
- Table source is aligned only when you press `Tab` in it.
- No `--help` flag and no `--screenshot` mode; unknown flags are ignored.
- Tables nested in quotes or lists stay as raw source.
- Vim `Ctrl-O` is free on Windows/Linux; Open is `Ctrl+Shift+O` there.
- Rendering depends on the OS webview, so fonts and spacing differ slightly per platform.

## Layout

- `src/main.ts`: editor setup, open/save flow, app wiring
- `src/livePreview.ts`: syntax tree to hide/style/widget decorations
- `src/tableModel.ts`: table parsing and inline rendering for cells
- `src/tableEdit.ts`: Tab navigation, alignment and cursor entry into drawn blocks
- `src/diagram.ts`: Mermaid rendering
- `src/format.ts`: bold, italic, code, strikethrough and link commands
- `src/links.ts`: link lookup, target safety rules, path resolution
- `src/images.ts`: image widget and cache
- `src/outline.ts`: heading outline panel
- `src/vimMode.ts`: vim extension, ex commands, mode label
- `src/bridge.ts`: Tauri calls, with browser fallbacks
- `src/styles.css`: theme and all visual styling
- `src-tauri/src/`: file I/O, launch args, native menu
- `public/fonts/`: bundled Inter (OFL)

## License

[MIT](LICENSE)

- The bundled Inter font keeps its own [OFL license](public/fonts/LICENSE-Inter.txt).
