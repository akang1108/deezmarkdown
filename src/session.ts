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

const WORDS_PER_MINUTE = 230;

export function countLabel(total: number, selected: number): string {
  if (selected > 0) return `${selected} of ${total} words`;
  const words = `${total} ${total === 1 ? "word" : "words"}`;
  return total < WORDS_PER_MINUTE ? words : `${words} · ${Math.round(total / WORDS_PER_MINUTE)} min read`;
}
