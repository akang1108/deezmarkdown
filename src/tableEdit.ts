import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import { Text } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { type Align, parseAligns, splitRow } from "./tableModel";

const MIN_WIDTH = 3;

function pad(text: string, width: number, align: Align): string {
  const gap = width - [...text].length;
  if (align === "right") return " ".repeat(gap) + text;
  if (align === "center") return " ".repeat(Math.floor(gap / 2)) + text + " ".repeat(Math.ceil(gap / 2));
  return text + " ".repeat(gap);
}

function delimiter(width: number, align: Align): string {
  const left = align === "left" || align === "center" ? ":" : "";
  const right = align === "right" || align === "center" ? ":" : "";
  return left + "-".repeat(width - left.length - right.length) + right;
}

function move(view: EditorView, step: 1 | -1): boolean {
  const { state } = view;
  const { doc } = state;
  const head = state.selection.main.head;
  const tree = ensureSyntaxTree(state, doc.length, 100) ?? syntaxTree(state);
  const table = [-1, 1]
    .map((side) => {
      let node = tree.resolveInner(head, side as -1 | 1);
      while (node.parent && node.name !== "Table") node = node.parent;
      return node;
    })
    .find((node) => node.name === "Table" && node.parent?.name === "Document");
  if (!table) return false;

  const first = doc.lineAt(table.from);
  const last = doc.lineAt(table.to);
  const lines: string[] = [];
  for (let n = first.number; n <= last.number; n++) lines.push(doc.line(n).text);
  const indent = /^\s*/.exec(lines[0])![0];
  const rows = lines.map((line) => splitRow(line));
  const columns = rows[0].length;
  // Reformatting a ragged row would silently drop its extra cells.
  // Still consume Tab, or the fallback indent would push the row into a code block.
  if (columns === 0 || rows.some((r) => r.length > columns)) return true;
  const aligns = parseAligns(lines[1]);

  const cursorLine = doc.lineAt(head);
  let row = cursorLine.number - first.number;
  let col = Math.max(0, rows[row].filter((c) => c.from <= head - cursorLine.from).length - 1);

  const cells = rows.filter((_, i) => i !== 1).map((r) => Array.from({ length: columns }, (_, i) => r[i]?.text ?? ""));
  // Index among rows without the delimiter; a cursor on the delimiter counts as the header's end.
  let at = row === 0 ? 0 : Math.max(0, row - 1);
  if (row === 1) col = columns - 1;
  col += step;
  if (col >= columns) {
    col = 0;
    at++;
  } else if (col < 0) {
    col = at === 0 ? 0 : columns - 1;
    at = Math.max(0, at - 1);
  }
  if (at >= cells.length) cells.push(Array<string>(columns).fill(""));

  const widths = Array.from({ length: columns }, (_, i) => Math.max(MIN_WIDTH, ...cells.map((r) => [...r[i]].length)));
  const render = (parts: string[]) => `${indent}| ${parts.join(" | ")} |`;
  const out = cells.map((r) => render(r.map((text, i) => pad(text, widths[i], aligns[i] ?? null))));
  out.splice(1, 0, render(widths.map((w, i) => delimiter(w, aligns[i] ?? null))));

  row = at === 0 ? 0 : at + 1;
  let offset = first.from;
  for (let i = 0; i < row; i++) offset += out[i].length + 1;
  const target = splitRow(out[row])[col];
  view.dispatch({
    // A Text insert keeps CRLF documents from receiving bare newlines inside one line.
    changes: { from: first.from, to: last.to, insert: Text.of(out) },
    selection: { anchor: offset + target.from + target.text.length },
    scrollIntoView: true,
    userEvent: "input.format",
  });
  return true;
}

export const nextCell = (view: EditorView): boolean => move(view, 1);
export const previousCell = (view: EditorView): boolean => move(view, -1);
