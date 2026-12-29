import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import { type EditorState, type Range, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, WidgetType } from "@codemirror/view";
import { mermaidSource } from "./blocks";
import { DiagramWidget, themeChanged } from "./diagram";
import { docPath, ImageWidget } from "./images";
import { openLink } from "./links";
import { renderInline, tableModel } from "./tableModel";

const HIDE = Decoration.replace({});

class BulletWidget extends WidgetType {
  eq(): boolean {
    return true;
  }
  toDOM(): HTMLElement {
    const el = document.createElement("span");
    el.className = "cm-bullet";
    el.textContent = "•";
    return el;
  }
}

class CheckboxWidget extends WidgetType {
  constructor(
    readonly checked: boolean,
    /** Distance from the widget start to the `[ ]` marker's opening bracket. */
    readonly markerOffset: number,
  ) {
    super();
  }
  eq(other: CheckboxWidget): boolean {
    return other.checked === this.checked && other.markerOffset === this.markerOffset;
  }
  toDOM(view: EditorView): HTMLElement {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.className = "cm-checkbox";
    box.checked = this.checked;
    box.addEventListener("mousedown", (e) => {
      e.preventDefault();
      const at = view.posAtDOM(box) + this.markerOffset + 1;
      view.dispatch({ changes: { from: at, to: at + 1, insert: this.checked ? " " : "x" } });
    });
    return box;
  }
  ignoreEvent(): boolean {
    return true;
  }
}

class RuleWidget extends WidgetType {
  eq(): boolean {
    return true;
  }
  toDOM(): HTMLElement {
    const el = document.createElement("span");
    el.className = "cm-rule";
    return el;
  }
}

class TableWidget extends WidgetType {
  constructor(readonly source: string, readonly model: ReturnType<typeof tableModel>) {
    super();
  }
  eq(other: TableWidget): boolean {
    return other.source === this.source;
  }
  toDOM(view: EditorView): HTMLElement {
    const wrap = document.createElement("div");
    wrap.className = "cm-table-wrap";
    const table = document.createElement("table");
    table.className = "cm-table";

    const fill = (tag: "th" | "td", row: typeof this.model.header, parent: HTMLElement) => {
      const tr = document.createElement("tr");
      row.forEach((cell, i) => {
        const td = document.createElement(tag);
        // Names, dates and figures read badly when broken; only longer prose should wrap.
        if (cell.text.length > 40) {
          // Cells ignore max-width, so an inner box is what stops prose from stretching the table.
          const prose = document.createElement("div");
          prose.className = "cm-cell-prose";
          prose.append(renderInline(cell.text));
          td.append(prose);
        } else {
          td.append(renderInline(cell.text));
          if (tag === "td") td.className = "cm-cell-short";
        }
        const align = this.model.aligns[i];
        if (align) td.style.textAlign = align;
        td.dataset.offset = String(cell.offset);
        tr.append(td);
      });
      parent.append(tr);
    };
    const head = document.createElement("thead");
    fill("th", this.model.header, head);
    const body = document.createElement("tbody");
    for (const row of this.model.rows) fill("td", row, body);
    table.append(head, body);
    wrap.append(table);

    // Clicking a cell drops the cursor at that cell's source, which flips the table back to raw text.
    wrap.addEventListener("mousedown", (e) => {
      // The scrollbar and the padding around the grid belong to the box, not to a cell.
      if (!(e.target as HTMLElement).closest("td, th")) return;
      e.preventDefault();
      const href = (e.target as HTMLElement).closest<HTMLElement>("[data-href]")?.dataset.href;
      if (href && (e.metaKey || e.ctrlKey)) {
        view.state.facet(openLink)(href);
        return;
      }
      const cell = (e.target as HTMLElement).closest<HTMLElement>("[data-offset]");
      const base = view.posAtDOM(wrap);
      const offset = Number(cell?.dataset.offset ?? 0);
      view.dispatch({ selection: { anchor: Math.min(base + offset, view.state.doc.length) } });
      view.focus();
    });
    return wrap;
  }
  ignoreEvent(): boolean {
    return true;
  }
}

function lineDeco(cls: string): Decoration {
  return Decoration.line({ class: cls });
}

/** Lines the selection touches; markup on these lines stays visible for editing. */
function activeLineSpans(state: EditorState): Array<[number, number]> {
  return state.selection.ranges.map((r) => {
    // A line-wise selection ends at the next line's start; that line isn't really being edited.
    const end = !r.empty && r.to > r.from && state.doc.lineAt(r.to).from === r.to ? r.to - 1 : r.to;
    return [state.doc.lineAt(r.from).number, state.doc.lineAt(end).number];
  });
}

export function buildDecorations(state: EditorState): DecorationSet {
  const { doc } = state;
  const tree = ensureSyntaxTree(state, doc.length, 100) ?? syntaxTree(state);
  const spans = activeLineSpans(state);
  const items: Array<Range<Decoration>> = [];

  const lineActive = (pos: number): boolean => {
    const n = doc.lineAt(pos).number;
    return spans.some(([a, b]) => n >= a && n <= b);
  };
  const blockActive = (from: number, to: number): boolean => {
    const a = doc.lineAt(from).number;
    const b = doc.lineAt(to).number;
    return spans.some(([x, y]) => x <= b && y >= a);
  };
  /** For markers drawn as something else, only a cursor on the marker itself needs the source. */
  const touches = (from: number, to: number): boolean => state.selection.ranges.some((r) => r.from <= to && r.to >= from);
  const hide = (from: number, to: number) => {
    if (to > from) items.push(HIDE.range(from, to));
  };
  const mark = (from: number, to: number, cls: string) => {
    if (to > from) items.push(Decoration.mark({ class: cls }).range(from, to));
  };
  const eachLine = (from: number, to: number, fn: (lineFrom: number, index: number, count: number) => void) => {
    const first = doc.lineAt(from).number;
    const last = doc.lineAt(to).number;
    for (let n = first; n <= last; n++) fn(doc.line(n).from, n - first, last - first + 1);
  };

  tree.iterate({
    enter(node) {
      const name = node.name;
      const { from, to } = node;

      if (/^ATXHeading[1-6]$/.test(name)) {
        const level = name.slice(-1);
        items.push(lineDeco(`cm-heading cm-h${level}`).range(doc.lineAt(from).from));
      } else if (name === "SetextHeading1" || name === "SetextHeading2") {
        const level = name.slice(-1);
        items.push(lineDeco(`cm-heading cm-h${level}`).range(doc.lineAt(from).from));
      } else if (name === "HeaderMark" && node.node.parent?.name.startsWith("ATXHeading")) {
        if (!lineActive(from)) {
          const spaced = doc.sliceString(to, to + 1) === " ";
          hide(from, spaced ? to + 1 : to);
        }
      } else if (name === "HeaderMark" && node.node.parent?.name.startsWith("SetextHeading")) {
        const heading = node.node.parent;
        if (!blockActive(heading.from, heading.to)) {
          items.push(lineDeco("cm-setext-underline").range(doc.lineAt(from).from));
          hide(from, to);
        }
      } else if (name === "Blockquote") {
        eachLine(from, to, (lineFrom) => items.push(lineDeco("cm-quote").range(lineFrom)));
      } else if (name === "QuoteMark") {
        if (!lineActive(from)) {
          const spaced = doc.sliceString(to, to + 1) === " ";
          hide(from, spaced ? to + 1 : to);
        }
      } else if (name === "FencedCode" || name === "CodeBlock") {
        const active = blockActive(from, to);
        const diagram = mermaidSource(state, node.node);
        if (diagram !== null && !active) {
          items.push(Decoration.replace({ widget: new DiagramWidget(diagram), block: true }).range(from, to));
          return false;
        }
        const fenced = name === "FencedCode";
        const marks: Array<{ from: number; to: number }> = [];
        for (let c = node.node.firstChild; c; c = c.nextSibling) {
          if (c.name === "CodeMark") marks.push({ from: c.from, to: c.to });
        }
        const hasClosing = fenced && marks.length >= 2;
        const info = node.node.getChild("CodeInfo");
        const lang = info ? doc.sliceString(info.from, info.to).split(/\s/)[0] : "";
        eachLine(from, to, (lineFrom, i, count) => {
          const line = doc.lineAt(lineFrom);
          let cls = "cm-codeblock";
          if (i === 0) cls += " cm-codeblock-first";
          if (i === count - 1) cls += " cm-codeblock-last";
          const isFence = fenced && (i === 0 || (hasClosing && i === count - 1));
          let attributes: Record<string, string> | undefined;
          if (isFence) {
            cls += " cm-codefence";
            // Only the text is hidden; the line keeps its height so nothing moves when the cursor arrives.
            if (!active) {
              cls += " cm-codefence-hidden";
              hide(line.from, line.to);
              if (i === 0 && lang) attributes = { "data-lang": lang };
            }
          }
          items.push(Decoration.line({ class: cls, attributes }).range(lineFrom));
        });
        return fenced ? undefined : false;
      } else if (name === "InlineCode") {
        mark(from, to, "cm-inline-code");
        if (!blockActive(from, to)) {
          for (let c = node.node.firstChild; c; c = c.nextSibling) {
            if (c.name === "CodeMark") hide(c.from, c.to);
          }
        }
      } else if (name === "StrongEmphasis" || name === "Emphasis" || name === "Strikethrough") {
        const cls = name === "StrongEmphasis" ? "cm-strong" : name === "Emphasis" ? "cm-em" : "cm-strike";
        mark(from, to, cls);
        if (!blockActive(from, to)) {
          for (let c = node.node.firstChild; c; c = c.nextSibling) {
            if (c.name === "EmphasisMark" || c.name === "StrikethroughMark") hide(c.from, c.to);
          }
        }
      } else if (name === "Link") {
        const marks: Array<{ from: number; to: number }> = [];
        for (let c = node.node.firstChild; c; c = c.nextSibling) {
          if (c.name === "LinkMark") marks.push({ from: c.from, to: c.to });
        }
        if (marks.length >= 2) {
          mark(marks[0].to, marks[1].from, "cm-link");
          if (!blockActive(from, to)) {
            hide(marks[0].from, marks[0].to);
            hide(marks[1].from, to);
          }
        }
      } else if (name === "URL" && node.node.parent?.name !== "Link" && node.node.parent?.name !== "Image") {
        mark(from, to, "cm-link");
      } else if (name === "Image") {
        const url = node.node.getChild("URL");
        const close = node.node.getChildren("LinkMark")[1];
        if (!url || !close) {
          mark(from, to, "cm-image-source");
          return undefined;
        }
        const widget = new ImageWidget(
          doc.sliceString(url.from, url.to).replace(/^<(.*)>$/, "$1"),
          doc.sliceString(from + 2, close.from),
          state.facet(docPath),
        );
        // While the source is being edited the picture stays beside it, so the page doesn't jump.
        if (blockActive(from, to)) {
          mark(from, to, "cm-image-source");
          items.push(Decoration.widget({ widget, side: 1 }).range(to));
        } else {
          items.push(Decoration.replace({ widget }).range(from, to));
        }
        return false;
      } else if (name === "Escape") {
        if (!lineActive(from)) hide(from, from + 1);
      } else if (name === "HorizontalRule") {
        if (lineActive(from)) {
          mark(from, to, "cm-muted");
        } else {
          items.push(lineDeco("cm-rule-line").range(doc.lineAt(from).from));
          items.push(Decoration.replace({ widget: new RuleWidget() }).range(from, to));
        }
      } else if (name === "ListMark") {
        const parentList = node.node.parent?.parent?.name;
        const task = node.node.nextSibling;
        const marker = task && task.name === "Task" ? task.firstChild : null;
        if (marker && marker.name === "TaskMarker") {
          const checked = /\[[xX]\]/.test(doc.sliceString(marker.from, marker.to));
          if (checked) mark(marker.to + 1, task!.to, "cm-task-done");
          if (!touches(from, marker.to)) {
            items.push(
              Decoration.replace({ widget: new CheckboxWidget(checked, marker.from - from) }).range(from, marker.to),
            );
          } else {
            mark(from, to, "cm-list-mark");
          }
        } else if (parentList === "BulletList" && !touches(from, to)) {
          items.push(Decoration.replace({ widget: new BulletWidget() }).range(from, to));
        } else {
          mark(from, to, "cm-list-mark");
        }
      } else if (name === "Table") {
        // A widget can't start mid-line, so tables nested in quotes or lists stay as raw source.
        const nested = node.node.parent?.name !== "Document";
        if (nested || blockActive(from, to)) {
          eachLine(from, to, (lineFrom) => items.push(lineDeco("cm-table-raw").range(lineFrom)));
        } else {
          const model = tableModel(node.node, (a, b) => doc.sliceString(a, b));
          if (model.header.length > 0) {
            const source = doc.sliceString(from, to);
            items.push(
              Decoration.replace({ widget: new TableWidget(source, model), block: true }).range(from, to),
            );
          }
        }
        return false;
      }
      return undefined;
    },
  });

  return Decoration.set(items, true);
}

export const livePreview = StateField.define<DecorationSet>({
  create: (state) => buildDecorations(state),
  update(value, tr) {
    if (tr.docChanged || tr.selection || tr.effects.some((e) => e.is(themeChanged)) || tr.startState.facet(docPath) !== tr.state.facet(docPath) || syntaxTree(tr.state) !== syntaxTree(tr.startState)) {
      return buildDecorations(tr.state);
    }
    return value;
  },
  provide: (field) => EditorView.decorations.from(field),
});
