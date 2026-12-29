import { ensureSyntaxTree, syntaxTree } from "@codemirror/language";
import { type EditorState, Facet } from "@codemirror/state";
import type { SyntaxNode } from "@lezer/common";

export type Target =
  | { kind: "web"; url: string }
  | { kind: "anchor"; slug: string }
  | { kind: "file"; path: string; slug?: string }
  | { kind: "unsaved" }
  | { kind: "blocked" };

/** Called when the user Mod-clicks a link. */
export const openLink = Facet.define<(href: string) => void, (href: string) => void>({
  combine: (values) => values[0] ?? (() => {}),
});

export function linkAt(state: EditorState, pos: number): string | null {
  const tree = ensureSyntaxTree(state, pos + 1, 100) ?? syntaxTree(state);
  for (let node: SyntaxNode | null = tree.resolveInner(pos, 1); node; node = node.parent) {
    const url = node.name === "URL" ? node : node.name === "Link" || node.name === "Autolink" ? node.getChild("URL") : null;
    if (url) return state.sliceDoc(url.from, url.to).replace(/^<(.*)>$/, "$1");
  }
  return null;
}

function decode(href: string): string {
  try {
    return decodeURIComponent(href);
  } catch {
    return href;
  }
}

/** `\\server\share` of a network path, or null for a local one. */
function share(path: string): string | null {
  const match = /^[\\/]{2}[^\\/]*[\\/]*[^\\/]*/.exec(path);
  return match ? match[0].replace(/\//g, "\\").toLowerCase() : null;
}

/**
 * Resolves `target` against the directory of `docPath`; null when a relative target has no document to anchor it.
 * Also null for a network path off the document's own share: merely reading it would send Windows credentials there.
 */
export function resolvePath(docPath: string | null, target: string): string | null {
  const path = decode(target);
  if (/^[\\/]\?\?[\\/]/.test(path)) return null;
  let resolved: string;
  if (/^([\\/]|[a-zA-Z]:)/.test(path)) {
    resolved = path;
  } else {
    if (!docPath) return null;
    const sep = docPath.includes("\\") && !docPath.includes("/") ? "\\" : "/";
    const parts = docPath.split(/[\\/]/).slice(0, -1);
    for (const part of path.split(/[\\/]/)) {
      if (part === "..") parts.pop();
      else if (part !== "." && part !== "") parts.push(part);
    }
    resolved = parts.join(sep);
  }
  const remote = share(resolved);
  return remote && remote !== share(docPath ?? "") ? null : resolved;
}

export function classifyHref(href: string, docPath: string | null): Target {
  if (href.startsWith("#")) return { kind: "anchor", slug: decode(href.slice(1)).toLowerCase() };
  if (/^(https?|mailto):/i.test(href)) return { kind: "web", url: href };
  if (/^www\./i.test(href)) return { kind: "web", url: `https://${href}` };
  // Any other scheme (two or more letters, so drive letters pass) could launch something.
  if (/^[a-z][a-z0-9+.-]+:/i.test(href)) return { kind: "blocked" };
  const hash = href.indexOf("#");
  const file = hash < 0 ? href : href.slice(0, hash);
  if (!/\.(md|markdown|txt)$/i.test(file)) {
    return /^[^\s@/\\]+@[^\s@/\\]+\.[a-z]+$/i.test(href) ? { kind: "web", url: `mailto:${href}` } : { kind: "blocked" };
  }
  const path = resolvePath(docPath, file);
  if (!path) return docPath ? { kind: "blocked" } : { kind: "unsaved" };
  return hash < 0 ? { kind: "file", path } : { kind: "file", path, slug: decode(href.slice(hash + 1)).toLowerCase() };
}
