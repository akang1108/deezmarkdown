import type { EditorState } from "@codemirror/state";
import type { SyntaxNode } from "@lezer/common";

/** The source of a finished, top-level ```mermaid block, or null. */
export function mermaidSource(state: EditorState, node: SyntaxNode): string | null {
  if (node.name !== "FencedCode" || node.parent?.name !== "Document") return null;
  const info = node.getChild("CodeInfo");
  if (!info || state.sliceDoc(info.from, info.to).split(/\s/)[0].toLowerCase() !== "mermaid") return null;
  if (node.getChildren("CodeMark").length < 2) return null;
  const text = node.getChild("CodeText");
  return text ? state.sliceDoc(text.from, text.to).trim() || null : null;
}

/** True for blocks drawn as one widget, which vertical cursor motion would otherwise step over. */
export function drawnAsBlock(state: EditorState, node: SyntaxNode): boolean {
  return node.name === "Table" || mermaidSource(state, node) !== null;
}
