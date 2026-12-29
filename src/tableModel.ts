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

/** Splits one table row on unescaped pipes; `from` is where each cell's trimmed text starts in the line. */
export function splitRow(line: string): Array<{ text: string; from: number }> {
  const bounds: Array<[number, number]> = [];
  let start = 0;
  for (let i = 0; i < line.length; i++) {
    if (line[i] === "\\") i++;
    else if (line[i] === "|") {
      bounds.push([start, i]);
      start = i + 1;
    }
  }
  bounds.push([start, line.length]);
  // Outer pipes delimit nothing, so the blank segments beside them aren't cells.
  if (bounds.length > 1 && line.slice(...bounds[0]).trim() === "") bounds.shift();
  if (bounds.length > 1 && line.slice(...bounds[bounds.length - 1]).trim() === "") bounds.pop();
  return bounds.map(([a, b]) => {
    const raw = line.slice(a, b);
    const text = raw.trim();
    return { text, from: text ? a + raw.indexOf(text) : a + Math.min(1, raw.length) };
  });
}

/** Builds the render model from a lezer `Table` node; offsets are relative to `table.from`. */
export function tableModel(table: SyntaxNode, source: (from: number, to: number) => string): TableModel {
  // Lezer emits no node for an empty cell, so cells come from the row text to keep columns in place.
  const cells = (row: SyntaxNode): TableCell[] =>
    splitRow(source(row.from, row.to)).map((c) => ({ text: c.text, offset: row.from - table.from + c.from }));

  let aligns: Align[] = [];
  let header: TableCell[] = [];
  const rows: TableCell[][] = [];
  for (let c = table.firstChild; c; c = c.nextSibling) {
    if (c.name === "TableHeader") header = cells(c);
    else if (c.name === "TableDelimiter") aligns = parseAligns(source(c.from, c.to));
    else if (c.name === "TableRow") rows.push(cells(c));
  }
  const width = header.length;
  const padded = rows.map((row) =>
    Array.from({ length: width }, (_, i) => row[i] ?? { text: "", offset: row[row.length - 1]?.offset ?? 0 }),
  );
  return { aligns, header, rows: padded };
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
    // A URL outside link syntax is the visible text, so it must not be dropped with the marks.
    if (c.name === "Autolink" || (c.name === "URL" && !["Link", "Image", "Autolink"].includes(node.name))) {
      const url = c.name === "URL" ? c : c.getChild("URL");
      if (url) {
        flush(c.from);
        const a = doc.createElement("a");
        a.className = "cm-link";
        a.textContent = text.slice(url.from, url.to);
        a.dataset.href = a.textContent;
        parent.appendChild(a);
        pos = c.to;
        continue;
      }
    }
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
    if (c.name === "URL") return text.slice(c.from, c.to).replace(/^<(.*)>$/, "$1");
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
