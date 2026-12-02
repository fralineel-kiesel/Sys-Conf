// Bestätigungsdialog als „Sheet“ (klappt wie bei Mac OS X unter der Toolbar heraus).
// Gefährliche Aktionen: Warn-Icon, Fokus zuerst auf „Abbrechen“.
import { h } from "./dom";
import { icon } from "./icons";
import { tbutton } from "./widgets";

export interface ConfirmOptions {
  title: string;
  message: string;
  confirmText: string;
  cancelText?: string;
  /** Gefährliche Aktion: Fokus liegt dann zuerst auf "Abbrechen". */
  danger?: boolean;
  /** Reiner Hinweis: nur ein Button (confirmText), kein "Abbrechen". */
  infoOnly?: boolean;
}

/** true, solange ein Dialog offen ist (Tastenkürzel werden dann ignoriert). */
export function dialogOpen(): boolean {
  return document.querySelector(".dialog-backdrop") !== null;
}

export function confirmDialog(opts: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    const close = (result: boolean) => {
      document.removeEventListener("keydown", onKey, true);
      backdrop.remove();
      resolve(result);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        close(false);
      }
    };

    const cancelBtn = tbutton(opts.cancelText ?? "Abbrechen", { onclick: () => close(false) });
    // Der Bestätigen-Button ist der Standard-Button (Aqua-Blau) – wie beim Mac
    const okBtn = tbutton(opts.confirmText, { primary: true, onclick: () => close(true) });
    const box = h(
      "div",
      { class: "sheet", role: "dialog", "aria-modal": "true", "aria-label": opts.title },
      h("div", { class: "sheet-icon ic-dark" }, icon(opts.danger ? "warning" : "question")),
      h(
        "div",
        { class: "sheet-main" },
        h("div", { class: "sheet-title" }, opts.title),
        h("p", {}, opts.message),
        h("div", { class: "dialog-actions" }, opts.infoOnly ? null : cancelBtn, okBtn),
      ),
    );

    const backdrop = h("div", { class: "dialog-backdrop" }, box);
    backdrop.addEventListener("mousedown", (e) => {
      if (e.target === backdrop) close(false);
    });
    document.addEventListener("keydown", onKey, true);
    document.body.append(backdrop);
    (opts.danger && !opts.infoOnly ? cancelBtn : okBtn).focus();
  });
}
