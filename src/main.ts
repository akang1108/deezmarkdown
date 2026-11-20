import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { LanguageDescription, syntaxHighlighting } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { search, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState, type Text } from "@codemirror/state";
import { drawSelection, EditorView, keymap } from "@codemirror/view";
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
  pickOpenPath,
  pickSavePath,
  readFile,
  setWindowTitle,
  showWindow,
  writeFile,
} from "./bridge";
import { askUnsaved, showError } from "./dialog";
import { livePreview } from "./livePreview";
import { fileName, windowTitle } from "./session";
import { StatusBar } from "./statusBar";
import { defineExCommands, vimExtension, watchMode } from "./vimMode";

const vimSlot = new Compartment();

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

  const status = new StatusBar(document.getElementById("status")!);

  const isDirty = () => savedDoc !== null && !view.state.doc.eq(savedDoc);

  const refresh = () => {
    const dirty = isDirty();
    status.update(view.state, { path, dirty, vimMode });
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
        keymap.of([...searchKeymap, ...historyKeymap, indentWithTab, ...defaultKeymap]),
        markdown({
          extensions: GFM,
          codeLanguages: (info) => LanguageDescription.matchLanguageName(languages, info, true),
        }),
        syntaxHighlighting(classHighlighter),
        livePreview,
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
    view.setState(createState(text));
    path = newPath;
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

  const openPath = async (target: string): Promise<void> => {
    if (!(await confirmDiscard())) return;
    try {
      load((await readFile(target)) ?? "", target);
    } catch (e) {
      showError(`Could not open: ${String(e)}`);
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
  view.focus();
  await showWindow();

  if (import.meta.env.DEV) {
    (window as unknown as { __deez: unknown }).__deez = { view, load };
  }
}

// The window is created hidden, so a startup failure must still reveal it or the app looks dead.
main().catch(async (e) => {
  showError(`Startup failed: ${String(e)}`);
  await showWindow();
});
