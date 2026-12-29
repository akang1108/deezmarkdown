import { markdown } from "@codemirror/lang-markdown";
import { EditorState, type Transaction } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { GFM } from "@lezer/markdown";
import { describe, expect, it } from "vitest";
import { hopsBlock, nextCell, previousCell, blockStop } from "./tableEdit";
import { splitRow } from "./tableModel";

function run(command: typeof nextCell, doc: string, cursor: number, crlf = false) {
  let state = EditorState.create({
    doc,
    selection: { anchor: cursor },
    extensions: [crlf ? EditorState.lineSeparator.of("\r\n") : [], markdown({ extensions: GFM })],
  });
  const view = {
    get state() {
      return state;
    },
    dispatch(spec: Parameters<EditorState["update"]>[0] | Transaction) {
      state = state.update(spec as Parameters<EditorState["update"]>[0]).state;
    },
  } as unknown as EditorView;
  const handled = command(view);
  return { handled, text: state.sliceDoc(), cursor: state.selection.main.head, state };
}

describe("splitRow", () => {
  it("keeps empty cells and escaped pipes", () => {
    expect(splitRow("| 1 |   | a\\|b |").map((c) => c.text)).toEqual(["1", "", "a\\|b"]);
  });
  it("handles rows without outer pipes", () => {
    expect(splitRow("a | b").map((c) => c.text)).toEqual(["a", "b"]);
  });
});

describe("table Tab navigation", () => {
  const table = "|a|long header|\n|:-|-:|\n|wider cell|2|";

  it("aligns the table and moves to the next cell", () => {
    const r = run(nextCell, table, 1);
    expect(r.text).toBe(
      "| a          | long header |\n| :--------- | ----------: |\n| wider cell |           2 |",
    );
    expect(r.state.sliceDoc(0, r.cursor).endsWith("long header")).toBe(true);
  });

  it("skips the delimiter row", () => {
    const r = run(nextCell, table, 10);
    expect(r.state.sliceDoc(0, r.cursor).endsWith("wider cell")).toBe(true);
  });

  it("appends a row after the last cell", () => {
    const r = run(nextCell, table, table.length - 1);
    expect(r.text.split("\n")).toHaveLength(4);
    expect(r.state.doc.lineAt(r.cursor).number).toBe(4);
  });

  it("goes backwards with Shift-Tab", () => {
    const r = run(previousCell, table, table.length - 1);
    expect(r.state.sliceDoc(0, r.cursor).endsWith("wider cell")).toBe(true);
  });

  it("keeps CRLF line endings", () => {
    const r = run(nextCell, "|a|b|\r\n|-|-|\r\n|1|2|", 1, true);
    expect(r.text).toBe("| a   | b   |\r\n| --- | --- |\r\n| 1   | 2   |");
    expect(r.state.doc.lines).toBe(3);
  });

  it("does nothing outside a table", () => {
    expect(run(nextCell, "plain", 2).handled).toBe(false);
  });

  it("leaves a row with extra cells alone rather than dropping them", () => {
    const doc = "|a|b|\n|-|-|\n|1|2|3|";
    // Tab is still consumed, or the fallback would indent the table into a code block.
    expect(run(nextCell, doc, 1)).toMatchObject({ handled: true, text: doc });
  });
});

describe("vertical movement into a table", () => {
  const doc = "intro\n\n|a|b|\n|-|-|\n|1|2|\n\noutro";
  const state = EditorState.create({ doc, extensions: [markdown({ extensions: GFM })] });
  const line = (n: number) => state.doc.line(n);
  const stop = (from: number, to: number) => {
    const at = blockStop(state, line(from).from, line(to).from);
    return at === null ? null : [state.doc.lineAt(at).number, at - state.doc.lineAt(at).from];
  };

  it("lands on the first row going down and the last row going up", () => {
    expect(stop(2, 6)).toEqual([3, 0]);
    expect(stop(6, 2)).toEqual([5, 0]);
  });
  it("leaves longer jumps and ordinary moves alone", () => {
    expect(stop(1, 7)).toBeNull();
    expect(stop(1, 2)).toBeNull();
    expect(stop(2, 3)).toBeNull();
  });
  it("spots an on-screen move that overshot its line because of a table", () => {
    // Lines 3-5 are the table.
    expect(hopsBlock(state, 2, 3, 6)).toBe(true);
    expect(hopsBlock(state, 6, 5, 2)).toBe(true);
    // A count can carry the target past the table while the screen position overshoots further.
    expect(hopsBlock(state, 2, 6, 7)).toBe(true);
    expect(hopsBlock(state, 2, 3, 3)).toBe(false);
    expect(hopsBlock(state, 1, 2, 2)).toBe(false);
    expect(hopsBlock(state, 6, 7, 7)).toBe(false);
  });
  it("stops at the near row when the table ends the document", () => {
    const end = EditorState.create({ doc: "x\n|a|\n|-|\n|1|", extensions: [markdown({ extensions: GFM })] });
    expect(end.doc.lineAt(blockStop(end, 0, end.doc.length)!).number).toBe(2);
  });
});

describe("vertical movement into a diagram", () => {
  const state = EditorState.create({ doc: "x\n\n```mermaid\ngraph TD\n```\n\ny", extensions: [markdown({ extensions: GFM })] });
  it("stops at its first or last line instead of stepping over", () => {
    const lineOf = (from: number, to: number) => state.doc.lineAt(blockStop(state, state.doc.line(from).from, state.doc.line(to).from)!).number;
    expect(lineOf(2, 6)).toBe(3);
    expect(lineOf(6, 2)).toBe(5);
    expect(hopsBlock(state, 2, 3, 6)).toBe(true);
  });
});
