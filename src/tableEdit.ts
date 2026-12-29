import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import { EditorSelection, EditorState, type Extension, Prec, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { getCM } from "@replit/codemirror-vim";
import { drawnAsBlock } from "./blocks";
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

/** Where a cursor moving from `from` to `to` should stop instead, if that move would hop over a drawn table or diagram. */
export function blockStop(state: EditorState, from: number, to: number): number | null {
  const { doc } = state;
  const start = doc.lineAt(from);
  const end = doc.lineAt(to).number;
  const down = end > start.number;
  for (let node = syntaxTree(state).topNode.firstChild; node; node = node.nextSibling) {
    if (!drawnAsBlock(state, node)) continue;
    const first = doc.lineAt(node.from).number;
    const last = doc.lineAt(node.to).number;
    const hops = down ? start.number === first - 1 && end >= last : start.number === last + 1 && end <= first;
    if (!hops) continue;
    const row = doc.line(down ? first : last);
    return row.from + Math.min(from - start.from, row.length);
  }
  return null;
}

/** Whether a move meant for line `target` reached `reached` (both 1-based) by stepping over a drawn block. */
export function hopsBlock(state: EditorState, start: number, target: number, reached: number): boolean {
  if (target === reached || reached > target !== target > start) return false;
  for (let node = syntaxTree(state).topNode.firstChild; node; node = node.nextSibling) {
    if (!drawnAsBlock(state, node)) continue;
    const first = state.doc.lineAt(node.from).number;
    const last = state.doc.lineAt(node.to).number;
    if (first <= Math.max(start, reached) && last >= Math.min(start, reached)) return true;
  }
  return false;
}

type VimAdapter = NonNullable<ReturnType<typeof getCM>>;
const patched = new WeakSet<VimAdapter>();

/**
 * Vim's j/k prefer the on-screen position when it lands past the counted line, which is meant for folds.
 * A drawn table or diagram triggers that too, so `dj` would delete the whole block.
 */
function keepVimOnLines(cm: VimAdapter, view: EditorView): void {
  if (patched.has(cm)) return;
  patched.add(cm);
  const findPosV = cm.findPosV.bind(cm);
  cm.findPosV = (start, amount, unit, goalColumn) => {
    const pos = findPosV(start, amount, unit, goalColumn);
    if (unit !== "line") return pos;
    // The adapter counts lines from 0.
    const target = Math.max(0, Math.min(view.state.doc.lines - 1, start.line + Math.round(amount)));
    if (hopsBlock(view.state, start.line + 1, target + 1, pos.line + 1)) pos.line = target;
    return pos;
  };
}

/** Lets the arrow keys and vim's j/k enter tables and diagrams, which are otherwise single blocks they step over. */
export function blockEntry(): Extension {
  // Only key-driven vertical moves are redirected, so clicks, search and outline jumps land where asked.
  let vertical = false;
  return [
    Prec.highest(
      EditorView.domEventHandlers({
        keydown: (e, view) => {
          const cm = getCM(view);
          if (cm) keepVimOnLines(cm, view);
          // Vim's own motions are handled above; redirecting them too would cut counts like `4j` short.
          const vimMotion = !!cm?.state.vim && !cm.state.vim.insertMode;
          vertical = !vimMotion && !e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown");
          return false;
        },
        mousedown: () => {
          vertical = false;
          return false;
        },
      }),
    ),
    EditorState.transactionFilter.of((tr) => {
      if (!vertical || tr.docChanged || !tr.selection) return tr;
      const before = tr.startState.selection.main;
      const after = tr.selection.main;
      if (tr.selection.ranges.length > 1) return tr;
      const stop = blockStop(tr.startState, before.head, after.head);
      if (stop === null) return tr;
      const selection = after.empty ? EditorSelection.cursor(stop) : EditorSelection.range(after.anchor, stop);
      return [tr, { selection, sequential: true, scrollIntoView: true }];
    }),
  ];
}
