import { markdownLanguage } from "@codemirror/lang-markdown";
import type { SyntaxNode } from "@lezer/common";

export type Align = "left" | "center" | "right" | null;

export interface TableCell {
  text: string;
  /** Offset of the cell's text from the start of the table source. */
  offset: number;
}

export interface TableModel {
  aligns: Align[];
  header: TableCell[];
  rows: TableCell[][];
}

export function parseAligns(delimiterRow: string): Align[] {
  return delimiterRow
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((cell) => {
      const c = cell.trim();
      const left = c.startsWith(":");
      const right = c.endsWith(":");
      if (left && right) return "center";
      if (right) return "right";
      if (left) return "left";
      return null;
    });
}

/** Builds the render model from a lezer `Table` node; offsets are relative to `table.from`. */
export function tableModel(table: SyntaxNode, source: (from: number, to: number) => string): TableModel {
  const cells = (row: SyntaxNode): TableCell[] => {
    const out: TableCell[] = [];
    for (let c = row.firstChild; c; c = c.nextSibling) {
      if (c.name === "TableCell") {
        out.push({ text: source(c.from, c.to).trim(), offset: c.from - table.from });
      }
    }
    return out;
  };

  let aligns: Align[] = [];
  let header: TableCell[] = [];
  const rows: TableCell[][] = [];
  for (let c = table.firstChild; c; c = c.nextSibling) {
    if (c.name === "TableHeader") header = cells(c);
    else if (c.name === "TableDelimiter") aligns = parseAligns(source(c.from, c.to));
    else if (c.name === "TableRow") rows.push(cells(c));
  }
  return { aligns, header, rows };
}

/** Renders inline markdown (bold, italic, code, links, strike) from a table cell into DOM nodes. */
export function renderInline(text: string, doc: Document = document): DocumentFragment {
  const tree = markdownLanguage.parser.parse(text);
  const out = doc.createDocumentFragment();
  const paragraph = tree.topNode.firstChild;
  if (!paragraph) {
    out.append(doc.createTextNode(text));
    return out;
  }
  appendChildren(paragraph, text, out, doc);
  return out;
}

const WRAPPERS: Record<string, string> = {
  StrongEmphasis: "strong",
  Emphasis: "em",
  Strikethrough: "s",
  InlineCode: "code",
  Link: "a",
};

const MARKS = new Set(["EmphasisMark", "StrikethroughMark", "CodeMark", "LinkMark", "URL", "LinkTitle", "LinkLabel"]);

function appendChildren(node: SyntaxNode, text: string, parent: Node, doc: Document): void {
  let pos = node.from;
  const flush = (to: number) => {
    if (to > pos) parent.appendChild(doc.createTextNode(text.slice(pos, to)));
  };
  for (let c = node.firstChild; c; c = c.nextSibling) {
    if (MARKS.has(c.name) && node.name !== "Link") {
      flush(c.from);
      pos = c.to;
      continue;
    }
    const tag = WRAPPERS[c.name];
    if (!tag) continue;
    flush(c.from);
    const el = doc.createElement(tag);
    if (c.name === "Link") {
      el.classList.add("cm-link");
      el.setAttribute("data-href", linkUrl(c, text));
      appendLinkText(c, text, el, doc);
    } else if (c.name === "InlineCode") {
      const first = c.firstChild;
      const last = c.lastChild;
      const from = first && first.name === "CodeMark" ? first.to : c.from;
      const to = last && last.name === "CodeMark" && last !== first ? last.from : c.to;
      el.textContent = text.slice(from, to);
    } else {
      appendChildren(c, text, el, doc);
    }
    parent.appendChild(el);
    pos = c.to;
  }
  flush(node.to);
}

function linkUrl(link: SyntaxNode, text: string): string {
  for (let c = link.firstChild; c; c = c.nextSibling) {
    if (c.name === "URL") return text.slice(c.from, c.to);
  }
  return "";
}

function appendLinkText(link: SyntaxNode, text: string, parent: Node, doc: Document): void {
  const marks: SyntaxNode[] = [];
  for (let c = link.firstChild; c; c = c.nextSibling) if (c.name === "LinkMark") marks.push(c);
  const from = marks[0] ? marks[0].to : link.from;
  const to = marks[1] ? marks[1].from : link.to;
  const inner = markdownLanguage.parser.parse(text.slice(from, to));
  const p = inner.topNode.firstChild;
  if (p) appendChildren(p, text.slice(from, to), parent, doc);
  else parent.appendChild(doc.createTextNode(text.slice(from, to)));
}
