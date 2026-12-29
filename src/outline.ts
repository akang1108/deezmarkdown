import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import type { EditorState, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { renderInline } from "./tableModel";

export interface Heading {
  level: number;
  text: string;
  from: number;
}

export function outline(state: EditorState): Heading[] {
  const tree = ensureSyntaxTree(state, state.doc.length, 100) ?? syntaxTree(state);
  const out: Heading[] = [];
  tree.iterate({
    enter(node) {
      const match = /^(ATX|Setext)Heading([1-6])$/.exec(node.name);
      if (!match) return;
      const line = state.doc.lineAt(node.from);
      const raw = state.sliceDoc(node.from, line.to).replace(/^#+\s*/, "").replace(/\s+#+\s*$/, "");
      // Rendering into an inert document keeps any markup in the heading from loading anything.
      const inert = document.implementation.createHTMLDocument();
      out.push({ level: Number(match[2]), text: renderInline(raw, inert).textContent!.trim(), from: line.from });
    },
  });
  return out;
}

export function headingSlugs(titles: string[]): string[] {
  const seen = new Map<string, number>();
  return titles.map((title) => {
    const base = title
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\s_-]/gu, "")
      .trim()
      .replace(/\s/g, "-");
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return n ? `${base}-${n}` : base;
  });
}

export function jumpTo(view: EditorView, from: number): void {
  view.dispatch({ selection: { anchor: from }, effects: EditorView.scrollIntoView(from, { y: "start", yMargin: 32 }) });
  view.focus();
}

export class OutlinePanel {
  private headings: Heading[] = [];
  private listed: Text | null = null;
  private timer: number | undefined;

  constructor(
    private readonly root: HTMLElement,
    private readonly view: () => EditorView,
  ) {
    root.addEventListener("mousedown", (e) => {
      e.preventDefault();
      const item = (e.target as HTMLElement).closest<HTMLElement>("[data-index]");
      // An edit still inside the debounce window leaves the stored offsets stale.
      if (item && this.view().state.doc !== this.listed) this.render();
      if (item && this.headings[Number(item.dataset.index)]) jumpTo(this.view(), this.headings[Number(item.dataset.index)].from);
    });
  }

  get open(): boolean {
    return this.root.classList.contains("open");
  }

  setOpen(open: boolean): void {
    this.root.classList.toggle("open", open);
    this.root.inert = !open;
    if (open) this.render();
  }

  /** Debounced on edits so typing in a long document doesn't rebuild the list per keystroke. */
  update(): void {
    if (!this.open) return;
    window.clearTimeout(this.timer);
    if (this.view().state.doc === this.listed) this.highlight();
    else this.timer = window.setTimeout(() => this.render(), 150);
  }

  private render(): void {
    const { state } = this.view();
    this.listed = state.doc;
    this.headings = outline(state);
    const title = document.createElement("div");
    title.className = "outline-title";
    title.textContent = this.headings.length ? "Outline" : "No headings yet";
    const items = this.headings.map((h, i) => {
      const item = document.createElement("button");
      item.className = `outline-item level-${h.level}`;
      item.textContent = h.text || "(untitled)";
      item.title = h.text;
      item.dataset.index = String(i);
      return item;
    });
    this.root.replaceChildren(title, ...items);
    this.highlight();
  }

  private highlight(): void {
    const head = this.view().state.selection.main.head;
    let current = -1;
    this.headings.forEach((h, i) => {
      if (h.from <= head) current = i;
    });
    this.root.querySelectorAll(".outline-item").forEach((el, i) => el.classList.toggle("current", i === current));
  }
}
