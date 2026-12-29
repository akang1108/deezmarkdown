import { type ChangeSpec, EditorSelection, type EditorState, type SelectionRange } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";

/** Length of the run of `char` ending (dir -1) or starting (dir 1) at `pos`. */
function run(text: string, pos: number, dir: 1 | -1, char: string): number {
  let n = 0;
  while (text[dir === 1 ? pos + n : pos - 1 - n] === char) n++;
  return n;
}

/** A run of `*` carries italic when odd and bold when two or more. */
function carries(marker: string, length: number): boolean {
  return marker === "*" ? length % 2 === 1 : length >= marker.length;
}

/** List, task, quote and heading markers that must stay outside inline formatting. */
const BLOCK_PREFIX = /^\s*(?:(?:(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?|>\s*|#{1,6}\s+))*/;

type Span = { from: number; to: number };

/** The text of each line a selection covers, without block markers or surrounding space. */
function spans(state: EditorState, range: SelectionRange): Span[] {
  if (range.empty) return [state.wordAt(range.from) ?? range];
  const out: Span[] = [];
  const last = state.doc.lineAt(range.to).number;
  for (let n = state.doc.lineAt(range.from).number; n <= last; n++) {
    const line = state.doc.line(n);
    let from = Math.max(range.from, line.from + BLOCK_PREFIX.exec(line.text)![0].length);
    let to = Math.min(range.to, line.to);
    const text = line.text.slice(from - line.from, Math.max(from, to) - line.from);
    from += text.length - text.trimStart().length;
    to -= text.length - text.trimEnd().length;
    if (from < to) out.push({ from, to });
  }
  return out;
}

/** True when `text` holds its own `marker` run, so its ends don't belong to one span. */
function hasInner(marker: string, text: string): boolean {
  const runs = text.match(marker[0] === "*" ? /\*+/g : marker[0] === "~" ? /~+/g : /`+/g);
  return runs?.some((r) => carries(marker, r.length)) ?? false;
}

/** The two marker ranges to delete if `span` is already formatted. */
function existing(state: EditorState, { from, to }: Span, marker: string): Span[] | null {
  if (from === to) return null;
  const size = marker.length;
  const char = marker[0];
  const line = state.doc.lineAt(from);
  const text = state.doc.sliceString(from, to);
  const before = run(line.text, from - line.from, -1, char);
  const after = run(line.text, to - line.from, 1, char);
  if (carries(marker, Math.min(before, after)) && !hasInner(marker, text)) {
    return [
      { from: from - size, to: from },
      { from: to, to: to + size },
    ];
  }
  const ends = Math.min(run(text, 0, 1, char), run(text, text.length, -1, char));
  if (text.length >= size * 2 && carries(marker, ends) && !hasInner(marker, text.slice(ends, -ends))) {
    return [
      { from, to: from + size },
      { from: to - size, to },
    ];
  }
  return null;
}

/** Wraps `span`, first dropping bold or strike markers inside it so they can't pair up wrongly. */
function wrap(state: EditorState, { from, to }: Span, marker: string): ChangeSpec[] {
  const changes: ChangeSpec[] = [];
  const text = state.doc.sliceString(from, to);
  let wrapped = false;
  if (marker.length === 2) {
    for (let i = text.indexOf(marker); i >= 0; i = text.indexOf(marker, i + 2)) {
      changes.push({ from: from + i, to: from + i + 2 });
    }
    const outside = state.doc.sliceString(Math.max(0, from - 2), from) + state.doc.sliceString(to, to + 2);
    wrapped = changes.length > 0 && outside === marker + marker;
  }
  if (!wrapped) changes.push({ from, insert: marker }, { from: to, insert: marker });
  return changes;
}

function toggle(marker: string) {
  return (view: EditorView): boolean => {
    const { state } = view;
    const perRange = state.selection.ranges.map((range) => spans(state, range));
    // Two cursors in one word must format it once.
    const unique = [...new Map(perRange.flat().map((s) => [`${s.from}:${s.to}`, s])).values()];
    const found = unique.map((span) => existing(state, span, marker));
    const unwrap = unique.length > 0 && found.every((f) => f !== null);
    const changes = state.changes(
      unique.flatMap((span, i): ChangeSpec[] => {
        if (unwrap) return found[i]!;
        if (found[i]) return [];
        return span.from === span.to ? [{ from: span.from, insert: marker + marker }] : wrap(state, span, marker);
      }),
    );
    const ranges = state.selection.ranges.map((range, i) => {
      const own = perRange[i];
      if (own.length === 0) return range.map(changes);
      const first = own[0];
      const last = own[own.length - 1];
      if (range.empty) {
        if (first.from === first.to) return EditorSelection.cursor(changes.mapPos(range.from, -1) + marker.length);
        return EditorSelection.cursor(changes.mapPos(range.from, range.from === first.to ? -1 : 1));
      }
      return EditorSelection.range(changes.mapPos(first.from, 1), changes.mapPos(last.to, -1));
    });
    view.dispatch({
      changes,
      selection: EditorSelection.create(ranges, state.selection.mainIndex),
      scrollIntoView: true,
      userEvent: "input.format",
    });
    return true;
  };
}

export const toggleBold = toggle("**");
export const toggleItalic = toggle("*");
export const toggleCode = toggle("`");
export const toggleStrike = toggle("~~");

export function insertLink(view: EditorView): boolean {
  const { state } = view;
  const change = state.changeByRange((range) => {
    const text = state.sliceDoc(range.from, range.to);
    const isUrl = /^(https?:\/\/|mailto:)\S+$/.test(text);
    const insert = isUrl ? `[](${text})` : `[${text}]()`;
    // Positions count a CRLF break once, unlike the length of the sliced string.
    const cursor = range.from + (isUrl || range.empty ? 1 : range.to - range.from + 3);
    return { changes: { from: range.from, to: range.to, insert }, range: EditorSelection.cursor(cursor) };
  });
  view.dispatch(change, { scrollIntoView: true, userEvent: "input.format" });
  return true;
}
