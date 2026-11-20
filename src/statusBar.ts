import type { EditorState, Text } from "@codemirror/state";
import { fileName, wordCount } from "./session";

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

  constructor(root: HTMLElement) {
    const spacer = el("span", "spacer");
    root.replaceChildren(this.name, this.mode, spacer, this.words, this.pos);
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
      this.words.textContent = `${wordCount(state.doc.toString())} words`;
    }
  }
}

function el(tag: string, cls: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = cls;
  return node;
}
