export type UnsavedChoice = "save" | "discard" | "cancel";

export function askUnsaved(name: string): Promise<UnsavedChoice> {
  return new Promise((resolve) => {
    const overlay = document.createElement("div");
    overlay.className = "modal-overlay";
    overlay.innerHTML = `
      <div class="modal" role="alertdialog" aria-modal="true" aria-labelledby="modal-title">
        <h2 id="modal-title"></h2>
        <p>Your changes will be lost if you don't save them.</p>
        <div class="modal-actions">
          <button data-choice="discard" class="danger">Don't Save</button>
          <span class="spacer"></span>
          <button data-choice="cancel">Cancel</button>
          <button data-choice="save" class="primary">Save</button>
        </div>
      </div>`;
    overlay.querySelector("h2")!.textContent = `Save changes to "${name}"?`;

    const previouslyFocused = document.activeElement as HTMLElement | null;
    // `inert` keeps Tab and clicks out of the editor while the prompt is up.
    const app = document.getElementById("app");
    app?.setAttribute("inert", "");
    const finish = (choice: UnsavedChoice) => {
      document.removeEventListener("keydown", onKey, true);
      app?.removeAttribute("inert");
      overlay.remove();
      previouslyFocused?.focus();
      resolve(choice);
    };
    // Capture phase keeps Enter/Esc away from the editor (and its vim layer) underneath.
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") finish("cancel");
      else if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) finish("save");
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    overlay.addEventListener("click", (e) => {
      const choice = (e.target as HTMLElement).closest("button")?.dataset.choice;
      if (choice) finish(choice as UnsavedChoice);
    });
    document.addEventListener("keydown", onKey, true);
    document.body.append(overlay);
    overlay.querySelector<HTMLButtonElement>('[data-choice="save"]')!.focus();
  });
}

let toastTimer: number | undefined;

export function showError(message: string): void {
  document.querySelector(".toast")?.remove();
  const toast = document.createElement("div");
  toast.className = "toast";
  toast.setAttribute("role", "alert");
  toast.textContent = message;
  toast.addEventListener("click", () => toast.remove());
  document.body.append(toast);
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => toast.remove(), 8000);
}
