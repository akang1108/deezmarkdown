// @vitest-environment jsdom
import { GFM } from "@lezer/markdown";
import { markdown } from "@codemirror/lang-markdown";
import { EditorSelection, EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { buildDecorations, livePreview } from "./livePreview";

interface Found {
  from: number;
  to: number;
  cls: string;
  replace: boolean;
  widget: string | null;
}

function decorations(doc: string, cursor = 0): Found[] {
  const state = EditorState.create({
    doc,
    selection: EditorSelection.single(Math.min(cursor, doc.length)),
    extensions: [markdown({ extensions: GFM }), livePreview],
  });
  const out: Found[] = [];
  const set = buildDecorations(state);
  set.between(0, doc.length, (from, to, value) => {
    const spec = value.spec as { class?: string; widget?: object };
    out.push({
      from,
      to,
      cls: spec.class ?? "",
      replace: !!(value as unknown as { point: boolean }).point,
      widget: spec.widget ? spec.widget.constructor.name : null,
    });
  });
  return out;
}

const hidden = (found: Found[]) => found.filter((f) => f.replace && !f.widget).map((f) => [f.from, f.to]);

describe("live preview", () => {
  it("hides heading marks away from the cursor and shows them on the active line", () => {
    const doc = "# Title\n\nbody";
    expect(hidden(decorations(doc, doc.length))).toContainEqual([0, 2]);
    expect(hidden(decorations(doc, 3))).not.toContainEqual([0, 2]);
  });

  it("styles headings with a level class", () => {
    const found = decorations("## Two\n\nx", 9);
    expect(found.some((f) => f.cls.includes("cm-h2"))).toBe(true);
  });

  it("hides emphasis markers only when the line is inactive", () => {
    const doc = "plain **bold** text\n\nother";
    expect(hidden(decorations(doc, doc.length))).toEqual(
      expect.arrayContaining([
        [6, 8],
        [12, 14],
      ]),
    );
    expect(hidden(decorations(doc, 3))).toEqual([]);
  });

  it("collapses a link to its text", () => {
    const doc = "see [site](http://x.y) now\n\nz";
    const found = decorations(doc, doc.length);
    expect(hidden(found)).toEqual(
      expect.arrayContaining([
        [4, 5],
        [9, 22],
      ]),
    );
    expect(found.some((f) => f.cls === "cm-link" && f.from === 5 && f.to === 9)).toBe(true);
  });

  it("replaces a table with a widget until the cursor enters it", () => {
    const doc = "| a | b |\n| - | - |\n| 1 | 2 |\n\nafter";
    const away = decorations(doc, doc.length);
    expect(away.some((f) => f.widget === "TableWidget" && f.from === 0)).toBe(true);
    const inside = decorations(doc, 12);
    expect(inside.some((f) => f.widget === "TableWidget")).toBe(false);
    expect(inside.filter((f) => f.cls === "cm-table-raw")).toHaveLength(3);
  });

  it("hides fences of an inactive code block and shows them when active", () => {
    const doc = "```js\nlet a = 1;\n```\n\nafter";
    const away = decorations(doc, doc.length);
    expect(away.filter((f) => f.cls.includes("cm-codefence-hidden"))).toHaveLength(2);
    const inside = decorations(doc, 8);
    expect(inside.filter((f) => f.cls.includes("cm-codefence-hidden"))).toHaveLength(0);
    expect(inside.filter((f) => f.cls.includes("cm-codeblock"))).toHaveLength(3);
  });

  it("renders task items as checkbox widgets", () => {
    const doc = "- [x] done\n- [ ] todo\n\nend";
    const found = decorations(doc, doc.length);
    expect(found.filter((f) => f.widget === "CheckboxWidget")).toHaveLength(2);
  });

  it("renders bullets as widgets", () => {
    const doc = "- one\n- two\n\nend";
    expect(decorations(doc, doc.length).filter((f) => f.widget === "BulletWidget")).toHaveLength(2);
  });

  it("handles an unterminated fence without hiding its content", () => {
    const doc = "```js\nlet a = 1;\n\nafter";
    const found = decorations(doc, doc.length);
    expect(found.some((f) => f.cls.includes("cm-codeblock"))).toBe(true);
  });

  it("keeps a multi-line emphasis visible while the cursor is on its last line", () => {
    const doc = "a **bold\nspans** lines";
    expect(hidden(decorations(doc, doc.length))).toEqual([]);
  });

  it("leaves a table inside a quote as raw source", () => {
    const doc = "> | a | b |\n> | - | - |\n> | 1 | 2 |\n\nend";
    expect(decorations(doc, doc.length).some((f) => f.widget === "TableWidget")).toBe(false);
  });

  it("does not reveal the next line when a selection ends at its start", () => {
    const doc = "# One\n# Two\n\nend";
    const state = EditorState.create({
      doc,
      selection: EditorSelection.range(0, 6),
      extensions: [markdown({ extensions: GFM }), livePreview],
    });
    const set = buildDecorations(state);
    const hiddenRanges: number[][] = [];
    set.between(0, doc.length, (from, to, v) => {
      if ((v as unknown as { point: boolean }).point) hiddenRanges.push([from, to]);
    });
    expect(hiddenRanges).toContainEqual([6, 8]);
  });

  it("does not throw on an empty document", () => {
    expect(decorations("")).toEqual([]);
  });
});
