// @vitest-environment jsdom
import { GFM } from "@lezer/markdown";
import { markdown } from "@codemirror/lang-markdown";
import { EditorState } from "@codemirror/state";
import { syntaxTree } from "@codemirror/language";
import type { SyntaxNode } from "@lezer/common";
import { describe, expect, it } from "vitest";
import { parseAligns, renderInline, tableModel } from "./tableModel";

function model(doc: string) {
  const state = EditorState.create({ doc, extensions: [markdown({ extensions: GFM })] });
  let table: SyntaxNode | null = null;
  syntaxTree(state).iterate({
    enter(n) {
      if (n.name === "Table") table = n.node;
    },
  });
  return tableModel(table!, (a, b) => state.doc.sliceString(a, b));
}

describe("table model", () => {
  it("reads header, rows and alignments", () => {
    const m = model("| a | b |\n|:--|--:|\n| 1 | 2 |\n| 3 | 4 |");
    expect(m.header.map((c) => c.text)).toEqual(["a", "b"]);
    expect(m.rows.map((r) => r.map((c) => c.text))).toEqual([
      ["1", "2"],
      ["3", "4"],
    ]);
    expect(m.aligns).toEqual(["left", "right"]);
  });

  it("records cell offsets relative to the table start", () => {
    const m = model("| a | b |\n| - | - |\n| 1 | 2 |");
    expect(m.header[0].offset).toBe(2);
    expect(m.rows[0][1].offset).toBe(20 + 6);
  });

  it("parses all alignment forms", () => {
    expect(parseAligns("| :-: | --- | ---: | :-- |")).toEqual(["center", null, "right", "left"]);
  });

  it("renders inline markdown to DOM", () => {
    const el = document.createElement("div");
    el.append(renderInline("a **b** `c` *d* ~~e~~"));
    expect(el.innerHTML).toBe("a <strong>b</strong> <code>c</code> <em>d</em> <s>e</s>");
  });

  it("renders links with their text", () => {
    const el = document.createElement("div");
    el.append(renderInline("see [here](http://x.y)"));
    expect(el.textContent).toBe("see here");
    expect(el.querySelector("a")?.getAttribute("data-href")).toBe("http://x.y");
  });
});

describe("renderInline links", () => {
  it("shows bare URLs and strips angle brackets", () => {
    const html = (text: string) => {
      const box = document.createElement("div");
      box.append(renderInline(text));
      return box;
    };
    expect(html("https://bare.com").textContent).toBe("https://bare.com");
    expect(html("<https://a.b>").textContent).toBe("https://a.b");
    expect(html("[a](<https://x.com>)").querySelector("a")!.dataset.href).toBe("https://x.com");
  });
});
