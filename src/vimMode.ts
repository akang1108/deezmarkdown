import { getCM, Vim, vim } from "@replit/codemirror-vim";
import type { Extension } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";

export function vimExtension(enabled: boolean): Extension {
  return enabled ? vim({ status: false }) : [];
}

export interface ExCommands {
  write(): Promise<void>;
  quit(): Promise<void>;
}

/** True in vim's normal mode, where Ctrl chords belong to vim. */
export function inNormalMode(view: EditorView): boolean {
  const state = getCM(view)?.state.vim;
  return !!state && !state.insertMode && !state.visualMode;
}

/** Registers `:w`, `:q`, `:wq`, `:x` once; they call back into the app instead of touching the file. */
export function defineExCommands(commands: ExCommands): void {
  Vim.defineEx("write", "w", () => void commands.write());
  Vim.defineEx("quit", "q", () => void commands.quit());
  Vim.defineEx("wq", "wq", () => void commands.write().then(commands.quit));
  Vim.defineEx("xit", "x", () => void commands.write().then(commands.quit));
}

/** Reports the vim mode label ("normal", "insert", "visual", "visual line"…) whenever it changes. */
export function watchMode(view: EditorView, onChange: (label: string | null) => void): void {
  const cm = getCM(view);
  if (!cm) {
    onChange(null);
    return;
  }
  onChange("normal");
  cm.on("vim-mode-change", (e: { mode: string; subMode?: string }) => {
    const sub = e.subMode === "linewise" ? " line" : e.subMode === "blockwise" ? " block" : "";
    onChange(e.mode + sub);
  });
}
