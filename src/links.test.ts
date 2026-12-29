// @vitest-environment jsdom
import { markdown } from "@codemirror/lang-markdown";
import { EditorState } from "@codemirror/state";
import { GFM } from "@lezer/markdown";
import { describe, expect, it } from "vitest";
import { classifyHref, linkAt, resolvePath } from "./links";
import { headingSlugs, outline } from "./outline";

const state = (doc: string) => EditorState.create({ doc, extensions: [markdown({ extensions: GFM })] });

describe("linkAt", () => {
  it("finds inline links, autolinks and bare URLs", () => {
    expect(linkAt(state("see [site](http://x.y) now"), 6)).toBe("http://x.y");
    expect(linkAt(state("<http://a.b>"), 3)).toBe("http://a.b");
    expect(linkAt(state("go to https://c.d/e now"), 10)).toBe("https://c.d/e");
    expect(linkAt(state("[s](<my notes.md>)"), 1)).toBe("my notes.md");
    expect(linkAt(state("plain"), 2)).toBeNull();
  });
});

describe("classifyHref", () => {
  it("only sends web and mail schemes to the OS", () => {
    expect(classifyHref("https://x.y", null)).toEqual({ kind: "web", url: "https://x.y" });
    expect(classifyHref("mailto:a@b.c", null).kind).toBe("web");
    expect(classifyHref("javascript:alert(1)", null).kind).toBe("blocked");
    expect(classifyHref("file:///etc/passwd", null).kind).toBe("blocked");
  });
  it("opens only markdown-like local files", () => {
    expect(classifyHref("../b%20c.md#x", "/a/d/n.md")).toEqual({ kind: "file", path: "/a/b c.md", slug: "x" });
    expect(classifyHref("run.sh", "/a/n.md").kind).toBe("blocked");
  });
  it("recognises in-document anchors", () => {
    expect(classifyHref("#my-part", null)).toEqual({ kind: "anchor", slug: "my-part" });
  });
});

describe("untrusted paths", () => {
  it("never reaches a network share the document is not on", () => {
    const attacks = ["\\\\evil\\s\\a.png", "%5C%5Cevil%5Cs%5Ca.png", "/\\evil\\s\\a.png", "/%2Fevil/s/a.png", "\\??\\UNC\\evil\\s"];
    for (const src of attacks) expect(resolvePath("C:\\d\\n.md", src)).toBeNull();
    expect(resolvePath("\\\\ok\\s\\n.md", "..\\..\\evil\\a.png")).toBeNull();
    expect(resolvePath("\\\\ok\\s\\n.md", "a.png")).toBe("\\\\ok\\s\\a.png");
  });
  it("treats a bare address as mail and keeps a file link's anchor", () => {
    expect(classifyHref("a@b.com", null)).toEqual({ kind: "web", url: "mailto:a@b.com" });
    expect(classifyHref("b.md#Sec", "/a/n.md")).toEqual({ kind: "file", path: "/a/b.md", slug: "sec" });
    expect(classifyHref("b.md", null)).toEqual({ kind: "unsaved" });
  });
});

describe("resolvePath", () => {
  it("handles POSIX and Windows paths", () => {
    expect(resolvePath("/a/b/n.md", "./img/x.png")).toBe("/a/b/img/x.png");
    expect(resolvePath("C:\\a\\n.md", "img/x.png")).toBe("C:\\a\\img\\x.png");
    expect(resolvePath("/a/n.md", "/abs.png")).toBe("/abs.png");
    expect(resolvePath(null, "x.png")).toBeNull();
    expect(resolvePath("/a/n.md", "100%.png")).toBe("/a/100%.png");
  });
});

describe("outline", () => {
  it("lists headings with inline markup removed, skipping code blocks", () => {
    const doc = "# A **b** [c](d)\n\n```\n# not\n```\n\nSub\n---\n\n## `x` ##";
    expect(outline(state(doc)).map((h) => [h.level, h.text])).toEqual([
      [1, "A b c"],
      [2, "Sub"],
      [2, "x"],
    ]);
  });
  it("makes GitHub-style slugs, numbering duplicates", () => {
    expect(headingSlugs(["My Part!", "My Part"])).toEqual(["my-part", "my-part-1"]);
  });
});
