import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface LaunchOptions {
  path: string | null;
  vim: boolean;
}

export type MenuAction = "open" | "save" | "save-as" | "toggle-vim" | "quit";

// The page also runs in a plain browser (vite dev, screenshots), where every native call degrades to a no-op.
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const MARKDOWN_FILTER = [{ name: "Markdown", extensions: ["md", "markdown", "txt"] }];

export async function launchOptions(): Promise<LaunchOptions> {
  if (!inTauri) {
    const params = new URLSearchParams(location.search);
    return { path: null, vim: !params.has("novim") };
  }
  const raw = await invoke<{ path: string | null; vim: boolean }>("launch_options");
  return { path: raw.path, vim: raw.vim };
}

/** Resolves to null when the file doesn't exist yet. */
export async function readFile(path: string): Promise<string | null> {
  return invoke<string | null>("read_file", { path });
}

export async function writeFile(path: string, text: string): Promise<void> {
  await invoke("write_file", { path, text });
}

export async function pickOpenPath(): Promise<string | null> {
  if (!inTauri) return null;
  const picked = await open({ multiple: false, directory: false, filters: MARKDOWN_FILTER });
  return typeof picked === "string" ? picked : null;
}

export async function pickSavePath(defaultName: string): Promise<string | null> {
  if (!inTauri) return null;
  return save({ defaultPath: defaultName, filters: MARKDOWN_FILTER });
}

export async function setWindowTitle(title: string): Promise<void> {
  document.title = title;
  if (inTauri) await getCurrentWindow().setTitle(title);
}

export async function showWindow(): Promise<void> {
  if (inTauri) await getCurrentWindow().show();
}

export async function closeWindow(): Promise<void> {
  // exit_app carries an exit code, so the backend's ExitRequested guard lets it through.
  if (inTauri) await invoke("exit_app");
}

export function onMenu(handler: (action: MenuAction) => void): void {
  if (inTauri) void listen<MenuAction>("menu", (e) => handler(e.payload));
}

export function onOpenPath(handler: (path: string) => void): void {
  if (inTauri) void listen<string>("open-path", (e) => handler(e.payload));
}

export function onFileDrop(handler: (path: string) => void): void {
  if (!inTauri) return;
  void getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type === "drop" && e.payload.paths.length > 0) handler(e.payload.paths[0]);
  });
}

export function onCloseRequested(handler: () => Promise<void>): void {
  if (!inTauri) return;
  void getCurrentWindow().onCloseRequested((event) => {
    event.preventDefault();
    void handler();
  });
}
