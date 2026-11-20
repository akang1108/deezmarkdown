import { describe, expect, it } from "vitest";
import { fileName, wordCount, windowTitle } from "./session";

describe("session helpers", () => {
  it("names unsaved documents Untitled", () => {
    expect(fileName(null)).toBe("Untitled");
  });

  it("takes the last segment of unix and windows paths", () => {
    expect(fileName("/a/b/notes.md")).toBe("notes.md");
    expect(fileName("C:\\docs\\notes.md")).toBe("notes.md");
  });

  it("marks dirty documents in the title", () => {
    expect(windowTitle("/a/n.md", true)).toBe("● n.md — deezmarkdown");
    expect(windowTitle("/a/n.md", false)).toBe("n.md — deezmarkdown");
  });

  it("counts whitespace-separated words", () => {
    expect(wordCount("")).toBe(0);
    expect(wordCount("  one two\nthree  ")).toBe(3);
  });
});
