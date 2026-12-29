import type { EditorState, Text } from "@codemirror/state";
import { countLabel, fileName, wordCount } from "./session";

export interface StatusInfo {
  path: string | null;
  dirty: boolean;
  vimMode: string | null;
}

export class StatusBar {
  private readonly name = el("span", "status-name");
  private readonly mode = el("span", "status-mode");
  private readonly pos = el("span", "status-pos");
  private readonly words = el("span", "status-words");
  private countedDoc: Text | null = null;
  private total = 0;

  constructor(root: HTMLElement, onOutline: () => void) {
    const outline = el("button", "status-outline");
    outline.textContent = "☰";
    outline.title = "Toggle outline";
    outline.setAttribute("aria-label", "Toggle outline");
    // mousedown is cancelled so the editor keeps focus.
    outline.addEventListener("mousedown", (e) => e.preventDefault());
    outline.addEventListener("click", onOutline);
    const spacer = el("span", "spacer");
    root.replaceChildren(outline, this.name, this.mode, spacer, this.words, this.pos);
  }

  update(state: EditorState, info: StatusInfo): void {
    this.name.textContent = `${fileName(info.path)}${info.dirty ? " ●" : ""}`;
    this.mode.textContent = info.vimMode ? info.vimMode.toUpperCase() : "";
    this.mode.dataset.mode = info.vimMode ?? "";
    const head = state.selection.main.head;
    const line = state.doc.lineAt(head);
    this.pos.textContent = `Ln ${line.number}, Col ${head - line.from + 1}`;
    // Cursor moves reuse the previous count; only an edit changes the document object.
    if (state.doc !== this.countedDoc) {
      this.countedDoc = state.doc;
      this.total = wordCount(state.doc.toString());
    }
    const selected = state.selection.ranges.reduce((n, r) => n + wordCount(state.sliceDoc(r.from, r.to)), 0);
    this.words.textContent = countLabel(this.total, selected);
    this.name.title = info.path ?? "";
  }
}

function el(tag: string, cls: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = cls;
  return node;
}
