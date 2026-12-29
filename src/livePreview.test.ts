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

  it("hides a setext underline until the cursor is in that heading", () => {
    const doc = "Title\n-----\n\nbody";
    expect(hidden(decorations(doc, doc.length))).toContainEqual([6, 11]);
    expect(hidden(decorations(doc, 2))).not.toContainEqual([6, 11]);
    expect(hidden(decorations(doc, 8))).not.toContainEqual([6, 11]);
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

  it("labels a fence with its language only while the fence is hidden", () => {
    const doc = "```ts title\nx\n```\n\nafter";
    const labels = (cursor: number) => {
      const state = EditorState.create({
        doc,
        selection: EditorSelection.single(cursor),
        extensions: [markdown({ extensions: GFM }), livePreview],
      });
      const out: string[] = [];
      buildDecorations(state).between(0, doc.length, (_from, _to, value) => {
        const spec = value.spec as { attributes?: Record<string, string> };
        if (spec.attributes?.["data-lang"]) out.push(spec.attributes["data-lang"]);
      });
      return out;
    };
    expect(labels(doc.length)).toEqual(["ts"]);
    expect(labels(12)).toEqual([]);
  });

  it("draws a mermaid block until the cursor enters it", () => {
    const doc = "```mermaid\ngraph TD; A-->B\n```\n\nafter";
    const away = decorations(doc, doc.length);
    expect(away.filter((f) => f.widget === "DiagramWidget").map((f) => [f.from, f.to])).toEqual([[0, 30]]);
    const inside = decorations(doc, 14);
    expect(inside.some((f) => f.widget === "DiagramWidget")).toBe(false);
    expect(inside.filter((f) => f.cls.includes("cm-codeblock"))).toHaveLength(3);
  });

  it("leaves unfinished, empty and nested mermaid blocks as code", () => {
    for (const doc of ["```mermaid\ngraph TD\n\nafter", "```mermaid\n```\n\nafter", "> ```mermaid\n> graph TD\n> ```\n\nafter"]) {
      expect(decorations(doc, doc.length).some((f) => f.widget === "DiagramWidget")).toBe(false);
    }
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

  it("keeps bullets and checkboxes rendered until the cursor is on the marker", () => {
    const widgets = (doc: string, cursor: number) => decorations(doc, cursor).filter((f) => f.widget).length;
    // Cursor in the item's text.
    expect(widgets("- one", 3)).toBe(1);
    expect(widgets("- [ ] todo", 8)).toBe(1);
    // Cursor on either edge of or inside the marker.
    expect(widgets("- one", 0)).toBe(0);
    expect(widgets("- one", 1)).toBe(0);
    expect(widgets("- [ ] todo", 3)).toBe(0);
    expect(widgets("- [ ] todo", 5)).toBe(0);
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
