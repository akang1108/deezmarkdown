export const APP_NAME = "deezmarkdown";

export function fileName(path: string | null): string {
  if (!path) return "Untitled";
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function windowTitle(path: string | null, dirty: boolean): string {
  return `${dirty ? "● " : ""}${fileName(path)} — ${APP_NAME}`;
}

export function wordCount(text: string): number {
  const words = text.match(/\S+/g);
  return words ? words.length : 0;
}
