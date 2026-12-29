import { EditorSelection, EditorState } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { describe, expect, it } from "vitest";
import { insertLink, toggleBold, toggleItalic } from "./format";


function run(command: typeof toggleBold, doc: string, anchor: number, head = anchor) {
  let state = EditorState.create({ doc, selection: { anchor, head } });
  command({
    get state() {
      return state;
    },
    dispatch(spec: Parameters<EditorState["update"]>[0]) {
      state = state.update(spec).state;
    },
  } as unknown as EditorView);
  const { from, to } = state.selection.main;
  return { text: state.sliceDoc(), selected: state.sliceDoc(from, to), from };
}

function apply(command: typeof toggleBold, doc: string, ranges: Array<[number, number]>, crlf = false) {
  let state = EditorState.create({
    doc,
    selection: EditorSelection.create(ranges.map(([a, b]) => EditorSelection.range(a, b))),
    extensions: [EditorState.allowMultipleSelections.of(true), crlf ? EditorState.lineSeparator.of("\r\n") : []],
  });
  command({
    get state() {
      return state;
    },
    dispatch(spec: Parameters<EditorState["update"]>[0]) {
      state = state.update(spec).state;
    },
  } as unknown as EditorView);
  return state.sliceDoc();
}

describe("formatting edge cases", () => {
  it("keeps markers in place in CRLF documents", () => {
    expect(apply(toggleBold, "hello\r\nworld", [[0, 6]], true)).toBe("**hello**\r\nworld");
    expect(apply(toggleBold, "hello\r\nworld", [[5, 11]], true)).toBe("hello\r\n**world**");
    expect(() => apply(insertLink, "a\r\nb\r\nc", [[0, 5]], true)).not.toThrow();
  });
  it("does not strip the markers of two separate spans", () => {
    expect(apply(toggleBold, "**a** and **b**", [[0, 15]])).toBe("**a and b**");
    expect(apply(toggleBold, "**a** and **b**", [[2, 13]])).toBe("**a and b**");
  });
  it("formats a word once when two cursors are in it", () => {
    expect(
      apply(toggleBold, "word", [
        [1, 1],
        [3, 3],
      ]),
    ).toBe("**word**");
  });
  it("wraps each line inside its list, quote or heading marker", () => {
    const doc = "- one\n- [ ] two\n\n> three\n# four";
    const bolded = "- **one**\n- [ ] **two**\n\n> **three**\n# **four**";
    expect(apply(toggleBold, doc, [[0, doc.length]])).toBe(bolded);
    expect(apply(toggleBold, bolded, [[0, bolded.length]])).toBe(doc);
  });
  it("leaves a bare cursor where it was in the word", () => {
    expect(run(toggleBold, "word", 2)).toMatchObject({ text: "**word**", selected: "", from: 4 });
  });
});

describe("formatting commands", () => {
  it("wraps and unwraps a selection", () => {
    expect(run(toggleBold, "a word b", 2, 6).text).toBe("a **word** b");
    expect(run(toggleBold, "a **word** b", 4, 8).text).toBe("a word b");
    expect(run(toggleBold, "a **word** b", 2, 10).text).toBe("a word b");
  });
  it("uses the word under a bare cursor", () => {
    expect(run(toggleItalic, "a word b", 4).text).toBe("a *word* b");
  });
  it("does not mistake bold markers for italic", () => {
    expect(run(toggleItalic, "**word**", 2, 6).text).toBe("***word***");
    expect(run(toggleItalic, "***word***", 3, 7).text).toBe("**word**");
  });
  it("opens an empty pair with the cursor inside", () => {
    const r = run(toggleBold, "a  b", 2);
    expect(r.text).toBe("a **** b");
    expect(r.from).toBe(4);
  });
  it("leaves surrounding spaces outside the markers", () => {
    expect(run(toggleBold, "a word b", 1, 7).text).toBe("a **word** b");
  });
  it("builds a link around text or a URL", () => {
    expect(run(insertLink, "see docs", 4, 8)).toMatchObject({ text: "see [docs]()", from: 11 });
    expect(run(insertLink, "https://x.y", 0, 11)).toMatchObject({ text: "[](https://x.y)", from: 1 });
  });
});
