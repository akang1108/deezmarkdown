import { StateEffect } from "@codemirror/state";
import { EditorView, ViewPlugin, WidgetType } from "@codemirror/view";

interface Drawing {
  url: string;
  width: number;
  height: number;
}

export const themeChanged = StateEffect.define<null>();

const dark = (): boolean => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;

const cache = new Map<string, Promise<Drawing>>();
/** Finished drawings, so a widget that reappears is full size at once and nothing below it jumps. */
const ready = new Map<string, Drawing>();
const MAX_CACHED = 100;
let queue: Promise<unknown> = Promise.resolve();
let count = 0;

async function render(source: string, isDark: boolean): Promise<Drawing> {
  // Loaded on first use: the library is far larger than the rest of the editor.
  const { default: mermaid } = await import("mermaid");
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    // Document directives must not loosen these.
    secure: ["secure", "securityLevel", "startOnLoad", "maxTextSize", "maxEdges"],
    suppressErrorRendering: true,
    // Its default stretches to 1200px, which shrinks the text once fitted to the column.
    gantt: { useWidth: 700 },
    theme: isDark ? "dark" : "default",
    // An SVG shown as an image can't see the app's web fonts, so text is measured with a system one.
    fontFamily: "system-ui, sans-serif",
  });
  const { svg, width, height } = await mermaid.render(`diagram-${++count}`, source);
  // As an image the SVG is inert: no scripts, no link clicks, no outside requests.
  const sized = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  sized.setAttribute("width", String(width));
  sized.setAttribute("height", String(height));
  const blob = new Blob([new XMLSerializer().serializeToString(sized)], { type: "image/svg+xml" });
  return { url: URL.createObjectURL(blob), width, height };
}

function draw(key: string, source: string, isDark: boolean): Promise<Drawing> {
  let drawing = cache.get(key);
  if (!drawing) {
    // Mermaid keeps global state, so renders take turns.
    drawing = queue.then(() => render(source, isDark));
    queue = drawing.catch(() => {});
    cache.set(key, drawing);
    void drawing.then(
      (d) => ready.set(key, d),
      () => {},
    );
    // Each edit of a diagram is a new entry, so old ones are dropped.
    if (cache.size > MAX_CACHED) {
      const oldest = cache.keys().next().value!;
      void cache.get(oldest)!.then((d) => URL.revokeObjectURL(d.url), () => {});
      cache.delete(oldest);
      ready.delete(oldest);
    }
  }
  return drawing;
}

export class DiagramWidget extends WidgetType {
  private readonly dark = dark();

  constructor(readonly source: string) {
    super();
  }

  eq(other: DiagramWidget): boolean {
    return other.source === this.source && other.dark === this.dark;
  }

  toDOM(view: EditorView): HTMLElement {
    const wrap = document.createElement("div");
    wrap.className = "cm-diagram";
    const key = `${this.dark}:${this.source}`;
    const show = ({ url, width, height }: Drawing) => {
      const img = document.createElement("img");
      img.alt = "Mermaid diagram";
      img.width = Math.round(width);
      img.height = Math.round(height);
      img.onload = () => view.requestMeasure();
      img.src = url;
      wrap.replaceChildren(img);
      view.requestMeasure();
    };
    const fail = (error: unknown) => {
      const message = document.createElement("div");
      message.className = "cm-diagram-error";
      message.textContent = `Diagram error: ${String(error instanceof Error ? error.message : error).split("\n")[0]}`;
      const code = document.createElement("pre");
      code.textContent = this.source;
      wrap.replaceChildren(message, code);
      view.requestMeasure();
    };

    const done = ready.get(key);
    if (done) show(done);
    else {
      wrap.textContent = "Drawing diagram…";
      draw(key, this.source, this.dark).then(show, fail);
    }

    wrap.addEventListener("mousedown", (e) => {
      e.preventDefault();
      // The line after the opening fence, which flips the block back to source.
      const fence = view.state.doc.lineAt(view.posAtDOM(wrap));
      view.dispatch({ selection: { anchor: Math.min(fence.to + 1, view.state.doc.length) } });
      view.focus();
    });
    return wrap;
  }

  ignoreEvent(): boolean {
    return true;
  }
}

/** Redraws diagrams when the OS switches between light and dark. */
export const followTheme = ViewPlugin.define((view) => {
  const query = window.matchMedia("(prefers-color-scheme: dark)");
  const redraw = () => view.dispatch({ effects: themeChanged.of(null) });
  query.addEventListener("change", redraw);
  return { destroy: () => query.removeEventListener("change", redraw) };
});
