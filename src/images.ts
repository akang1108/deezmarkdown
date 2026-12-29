import { Facet } from "@codemirror/state";
import { type EditorView, WidgetType } from "@codemirror/view";
import { readImage } from "./bridge";
import { resolvePath } from "./links";

/** Path of the open document; relative image sources resolve against it. */
export const docPath = Facet.define<string | null, string | null>({
  combine: (values) => values[0] ?? null,
});

const cache = new Map<string, Promise<string>>();

/** Drops loaded images so a reopened document picks up files that changed on disk. */
export function clearImageCache(): void {
  for (const url of cache.values()) void url.then(URL.revokeObjectURL, () => {});
  cache.clear();
}

function load(path: string): Promise<string> {
  let url = cache.get(path);
  if (!url) {
    url = readImage(path).then((blob) => URL.createObjectURL(blob));
    url.catch(() => cache.delete(path));
    cache.set(path, url);
  }
  return url;
}

export class ImageWidget extends WidgetType {
  constructor(
    readonly src: string,
    readonly alt: string,
    readonly base: string | null,
  ) {
    super();
  }

  eq(other: ImageWidget): boolean {
    return other.src === this.src && other.alt === this.alt && other.base === this.base;
  }

  toDOM(view: EditorView): HTMLElement {
    const wrap = document.createElement("span");
    wrap.className = "cm-image";
    const fail = (why: string) => {
      wrap.classList.add("cm-image-missing");
      wrap.textContent = `${this.alt || this.src} (${why})`;
      view.requestMeasure();
    };
    const show = (url: string) => {
      const img = document.createElement("img");
      img.alt = this.alt;
      img.title = this.alt;
      img.onload = () => view.requestMeasure();
      img.onerror = () => fail("not a readable image");
      img.src = url;
      wrap.append(img);
    };

    if (/^data:image\//i.test(this.src)) show(this.src);
    // Fetching remote images would tell their server that the document was opened.
    else if (/^(https?:)?\/\//i.test(this.src)) fail("remote image not loaded");
    else {
      const path = resolvePath(this.base, this.src);
      if (path) load(path).then(show, () => fail("image not found"));
      else fail(this.base ? "network path not loaded" : "save the document to load relative images");
    }

    wrap.addEventListener("mousedown", (e) => {
      e.preventDefault();
      view.dispatch({ selection: { anchor: view.posAtDOM(wrap) } });
      view.focus();
    });
    return wrap;
  }

  ignoreEvent(): boolean {
    return true;
  }
}
