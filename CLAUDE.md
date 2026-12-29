# deezmarkdown

- Tauri 2 + CodeMirror 6 markdown editor with a single live-preview pane.
- Rust backend in `src-tauri/`, TypeScript frontend in `src/`.
- Usage, layout and limitations: [README.md](README.md)

## Commands

- `make` lists targets.
- `make check` runs typecheck, clippy (`-D warnings`) and all tests; run before committing.
- `make dev` runs the hot-reload app; `make run FILE=x.md` opens a file.

## Gotchas

- OS screen capture is blocked here, so check visuals in headless Chromium instead.
  - Run `npx vite --port 1420`, then drive the page with `playwright-core` from `/tmp/claude/`.
  - Browsers live in `~/Library/Caches/ms-playwright`; use the `chrome-headless-shell` binary.
  - In dev, `window.__deez` exposes `{ view, load(text, path) }` to set a document.
  - Native calls are no-ops in a plain browser (`inTauri` in `src/bridge.ts`).
- Live rendering is one `StateField` in `src/livePreview.ts` built from the lezer syntax tree.
  - It must be a field, not a plugin, because tables are block-replace decorations.
- Markup is hidden with replace decorations except on lines the selection touches.
  - Bullets and checkboxes stand in for their markers, so they reveal only when the selection touches the marker.
- The cursor anywhere in a table reveals its raw source; otherwise a `TableWidget` renders it.
- CodeMirror's base theme beats plain `.cm-*` selectors.
  - Prefix overrides with `.cm-editor`, e.g. `.cm-editor .cm-content`.
- A drawn table or diagram is one block to vertical motion; `blockEntry` in `src/tableEdit.ts` steps into it.
  - New block widgets must be listed in `drawnAsBlock` in `src/blocks.ts`.
  - Vim needs its own patch to `findPosV`, or `dj` above a table deletes all of it.
- No vertical `margin` on editor lines or block widgets; use padding.
  - CodeMirror doesn't measure margins, so arrow keys and clicks drift onto the wrong line.
- Lezer emits no node for an empty table cell; use `splitRow` in `src/tableModel.ts` for columns.
- `beforeDevCommand` must stay a bare `vite`.
  - Through `npm run dev`, closing the app leaves Vite orphaned on port 1420.
- `tauri dev` runs the app from `src-tauri/`, so `make run` makes `FILE` absolute first.
- The CSP needs `connect-src ipc: http://ipc.localhost`.
  - Without it IPC falls back to postMessage, and raw byte responses arrive as `number[]`.
  - The browser dev page can't catch this; check native-only paths in a built app.
- Diagrams are shown as `<img>` SVGs; never insert Mermaid output into the DOM.
- Links and images are untrusted input; keep the scheme and extension checks in `links.ts` and `files.rs`.
- Regenerate icons from `src-tauri/icons/icon.svg`: render a 1024px PNG, then `npm run tauri -- icon <png>`.
  - Delete the generated `android/` and `ios/` folders.
- Vim mode is `@replit/codemirror-vim` in a `Compartment`; `Mod-Alt-v` toggles it.
- The native menu has no Undo/Redo on purpose.
  - A native undo would bypass CodeMirror's history.
- Every quit path must reach the frontend's unsaved-changes prompt.
  - Cmd+Q is a custom menu item, and `RunEvent::ExitRequested` without a code is prevented and forwarded.
  - The frontend exits through the `exit_app` command, whose exit code lets it past that guard.
- Finder "Open With" on a cold launch is stashed in `PendingOpen` and returned by `launch_options`.
- CRLF files keep CRLF via `EditorState.lineSeparator`; save with `state.sliceDoc()`, not `doc.toString()`.
- Windows/Linux menus skip the Edit menu and use `Ctrl+Shift+O` for Open to leave vim's Ctrl keys alone.
- While the unsaved prompt is open, `#app` is `inert` so Tab and clicks can't reach the editor.
- The window starts hidden and is shown after the first render to avoid a white flash.
- Dirty state is `doc.eq(savedDoc)`, which is cheap because CodeMirror shares unchanged text nodes.
- Rust 1.93 toolchain; check new Tauri crates still build before bumping.
