import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { LanguageDescription, syntaxHighlighting } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { search, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState, type Text } from "@codemirror/state";
import { drawSelection, EditorView, keymap, placeholder } from "@codemirror/view";
import { classHighlighter } from "@lezer/highlight";
import { GFM } from "@lezer/markdown";
import "./styles.css";
import {
  closeWindow,
  launchOptions,
  type MenuAction,
  onCloseRequested,
  onFileDrop,
  onMenu,
  onOpenPath,
  openExternal,
  pickOpenPath,
  pickSavePath,
  readFile,
  setWindowTitle,
  showWindow,
  writeFile,
} from "./bridge";
import { askUnsaved, showError } from "./dialog";
import { followTheme } from "./diagram";
import { insertLink, toggleBold, toggleCode, toggleItalic, toggleStrike } from "./format";
import { clearImageCache, docPath } from "./images";
import { classifyHref, linkAt, openLink } from "./links";
import { livePreview } from "./livePreview";
import { headingSlugs, jumpTo, outline, OutlinePanel } from "./outline";
import { fileName, windowTitle } from "./session";
import { StatusBar } from "./statusBar";
import { nextCell, previousCell, blockEntry } from "./tableEdit";
import { defineExCommands, inNormalMode, vimExtension, watchMode } from "./vimMode";

const vimSlot = new Compartment();
const pathSlot = new Compartment();

const isMac = navigator.platform.startsWith("Mac");
const openShortcut = isMac ? "⌘O" : "Ctrl+Shift+O";
const DEFAULT_FONT_SIZE = 16;

// Outside macOS these chords are Ctrl keys, which vim's normal mode owns.
const format = (command: (view: EditorView) => boolean) => (view: EditorView) =>
  (isMac || !inNormalMode(view)) && command(view);

function usesCrlf(text: string): boolean {
  return text.includes("\r\n") && !/(^|[^\r])\n/.test(text);
}

async function main(): Promise<void> {
  const options = await launchOptions();
  let vimOn = options.vim;
  let vimMode: string | null = null;
  let path: string | null = null;
  let savedDoc: Text | null = null;
  let lastTitle = "";

  const outlinePanel = new OutlinePanel(document.getElementById("outline")!, () => view);
  const toggleOutline = () => {
    outlinePanel.setOpen(!outlinePanel.open);
    localStorage.setItem("outline", outlinePanel.open ? "open" : "closed");
  };
  const status = new StatusBar(document.getElementById("status")!, toggleOutline);

  let fontSize = Number(localStorage.getItem("fontSize")) || DEFAULT_FONT_SIZE;
  const setFontSize = (size: number) => {
    fontSize = Math.min(28, Math.max(11, size));
    localStorage.setItem("fontSize", String(fontSize));
    document.documentElement.style.setProperty("--font-size", `${fontSize}px`);
  };
  setFontSize(fontSize);

  const jumpToSlug = (slug: string) => {
    const headings = outline(view.state);
    const found = headings[headingSlugs(headings.map((h) => h.text)).indexOf(slug)];
    if (found) jumpTo(view, found.from);
    else showError(`No heading matches #${slug}`);
  };

  const follow = (href: string) => {
    const target = classifyHref(href, path);
    if (target.kind === "web") {
      openExternal(target.url).catch((e) => showError(`Could not open link: ${String(e)}`));
    } else if (target.kind === "file") {
      void openPath(target.path, true).then((opened) => {
        if (opened && target.slug) jumpToSlug(target.slug);
      });
    } else if (target.kind === "anchor") {
      jumpToSlug(target.slug);
    } else if (target.kind === "unsaved") {
      showError("Save the document before following relative links");
    } else {
      showError(`Only web, mail and Markdown links can be opened: ${href}`);
    }
  };

  const isDirty = () => savedDoc !== null && !view.state.doc.eq(savedDoc);

  const refresh = () => {
    const dirty = isDirty();
    status.update(view.state, { path, dirty, vimMode });
    outlinePanel.update();
    const title = windowTitle(path, dirty);
    if (title !== lastTitle) {
      lastTitle = title;
      void setWindowTitle(title);
    }
  };

  const createState = (doc: string) =>
    EditorState.create({
      doc,
      extensions: [
        // Keep Windows files CRLF; otherwise a one-character edit would rewrite every line ending on save.
        usesCrlf(doc) ? EditorState.lineSeparator.of("\r\n") : [],
        vimSlot.of(vimExtension(vimOn)),
        history(),
        drawSelection(),
        search({ top: true }),
        pathSlot.of(docPath.of(path)),
        openLink.of(follow),
        placeholder(`Start writing, or press ${openShortcut} to open a file`),
        keymap.of([
          { key: "Mod-b", run: format(toggleBold) },
          { key: "Mod-i", run: format(toggleItalic) },
          { key: "Mod-e", run: format(toggleCode) },
          { key: "Mod-Shift-x", run: format(toggleStrike) },
          { key: "Mod-k", run: format(insertLink) },
          { key: "Tab", run: nextCell, shift: previousCell },
          ...searchKeymap,
          ...historyKeymap,
          indentWithTab,
          ...defaultKeymap,
        ]),
        EditorView.domEventHandlers({
          mousedown: (event, view) => {
            const link = (event.target as HTMLElement).closest(".cm-link");
            if (!link || !(isMac ? event.metaKey : event.ctrlKey)) return false;
            const href = linkAt(view.state, view.posAtDOM(link));
            if (!href) return false;
            event.preventDefault();
            follow(href);
            return true;
          },
        }),
        markdown({
          extensions: GFM,
          codeLanguages: (info) => LanguageDescription.matchLanguageName(languages, info, true),
        }),
        syntaxHighlighting(classHighlighter),
        livePreview,
        blockEntry(),
        followTheme,
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ spellcheck: "true", autocorrect: "on" }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged || update.selectionSet) refresh();
        }),
      ],
    });

  const view = new EditorView({ state: createState(""), parent: document.getElementById("editor")! });
  savedDoc = view.state.doc;
  watchMode(view, (label) => {
    vimMode = label;
    refresh();
  });

  const load = (text: string, newPath: string | null) => {
    clearImageCache();
    path = newPath;
    view.setState(createState(text));
    savedDoc = view.state.doc;
    watchMode(view, (label) => {
      vimMode = label;
      refresh();
    });
    refresh();
    view.focus();
  };

  const writeTo = async (target: string): Promise<boolean> => {
    const doc = view.state.doc;
    try {
      await writeFile(target, view.state.sliceDoc());
    } catch (e) {
      showError(`Could not save: ${String(e)}`);
      return false;
    }
    if (target !== path) view.dispatch({ effects: pathSlot.reconfigure(docPath.of(target)) });
    path = target;
    savedDoc = doc;
    refresh();
    return true;
  };

  const saveAs = async (): Promise<boolean> => {
    const target = await pickSavePath(path ?? "Untitled.md");
    return target ? writeTo(target) : false;
  };

  const save = async (): Promise<boolean> => (path ? writeTo(path) : saveAs());

  /** True when it's safe to replace or close the document. */
  let pendingConfirm: Promise<boolean> | null = null;
  const confirmDiscard = (): Promise<boolean> => {
    if (!isDirty()) return Promise.resolve(true);
    // Cmd+W twice or a drop during the prompt must not stack a second dialog.
    pendingConfirm ??= (async () => {
      const before = view.state.doc;
      const choice = await askUnsaved(fileName(path));
      if (choice === "cancel") return false;
      if (choice === "discard") return true;
      const saved = await save();
      // Typing during the async save would be thrown away by the caller, so make the user decide again.
      return saved && view.state.doc.eq(before);
    })().finally(() => {
      pendingConfirm = null;
    });
    return pendingConfirm;
  };

  const openPath = async (target: string, mustExist = false): Promise<boolean> => {
    if (!(await confirmDiscard())) return false;
    try {
      const text = await readFile(target);
      // A broken link must not turn into a new empty document.
      if (text === null && mustExist) {
        showError(`File not found: ${target}`);
        return false;
      }
      load(text ?? "", target);
      return true;
    } catch (e) {
      showError(`Could not open: ${String(e)}`);
      return false;
    }
  };

  const quit = async (): Promise<void> => {
    if (await confirmDiscard()) await closeWindow();
  };

  const toggleVim = () => {
    vimOn = !vimOn;
    view.dispatch({ effects: vimSlot.reconfigure(vimExtension(vimOn)) });
    watchMode(view, (label) => {
      vimMode = label;
      refresh();
    });
    refresh();
  };

  const actions: Record<MenuAction, () => Promise<unknown> | void> = {
    open: async () => {
      const picked = await pickOpenPath();
      if (picked) await openPath(picked);
    },
    save,
    "save-as": saveAs,
    "toggle-vim": toggleVim,
    "toggle-outline": toggleOutline,
    "zoom-in": () => setFontSize(fontSize + 1),
    "zoom-out": () => setFontSize(fontSize - 1),
    "zoom-reset": () => setFontSize(DEFAULT_FONT_SIZE),
    quit,
  };

  defineExCommands({ write: async () => void (await save()), quit });
  onMenu((action) => void actions[action]());
  onOpenPath((p) => void openPath(p));
  onFileDrop((p) => void openPath(p));
  onCloseRequested(quit);

  if (options.path) {
    try {
      load((await readFile(options.path)) ?? "", options.path);
    } catch (e) {
      showError(`Could not open: ${String(e)}`);
    }
  }
  refresh();
  outlinePanel.setOpen(localStorage.getItem("outline") === "open");
  view.focus();
  await showWindow();

  if (import.meta.env.DEV) {
    (window as unknown as { __deez: unknown }).__deez = { view, load, menu: (action: MenuAction) => actions[action]() };
  }
}

// The window is created hidden, so a startup failure must still reveal it or the app looks dead.
main().catch(async (e) => {
  showError(`Startup failed: ${String(e)}`);
  await showWindow();
});
