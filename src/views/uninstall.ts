// Einstellungen → „Sys-Conf entfernen“ (Etappe 7, Sicherheitsregel 23).
// Karte + Sheet: zeigt den erkannten Modus und GENAU, was gelöscht wird (Vorschau vom Backend,
// feste Liste in uninstall.rs). Das Frontend schickt nur zwei Häkchen – nie einen Pfad.
import { backend, errorText } from "../api";
import { events } from "../events";
import { nav } from "../nav";
import { PAWNIO_SHARED_HINT } from "../tempsutil";
import {
  accountHint,
  confirmLabel,
  hasWork,
  MODE_TEXT,
  pawnioHint,
  removeLines,
  resultTitle,
  staysLines,
  WINDOWS_STAYS,
  type UninstallPreview,
  type UninstallResult,
} from "../uninstallutil";
import { h, replaceChildren } from "../ui/dom";
import { icon } from "../ui/icons";
import { status } from "../ui/statusbar";
import { checkbox, linkButton, progress, statusDot, tbutton } from "../ui/widgets";

/** Inhalt der Karte (unterste Karte der Einstellungen). */
export function uninstallCard(body: HTMLElement): void {
  replaceChildren(
    body,
    h(
      "p",
      { class: "dim small" },
      "Entfernt Sys-Conf und seine Daten von diesem PC (nur dieses Konto). Vorher zeigt ein Fenster genau, was gelöscht wird und was bleibt.",
    ),
    h("div", { class: "panel-actions" }, tbutton("Sys-Conf entfernen …", { onclick: () => void openUninstallSheet() })),
  );
}

export interface SheetHandlers {
  start: (pawnio: boolean, backup: boolean) => void;
  cancel: () => void;
  showPower: () => void;
}

function list(items: string[]): HTMLElement {
  return h("ul", { class: "sheet-list" }, ...items.map((t) => h("li", {}, t)));
}

/** Das Bestätigungs-Sheet (auch für die Galerie: Handler tun dort nichts). */
export function uninstallSheetContent(pv: UninstallPreview, on: SheetHandlers): HTMLElement {
  const p = pv.plan;
  let withPawnio = p.pawnio?.defaultOn ?? false;
  let withBackup = p.backupOffered && pv.backupFiles > 0;

  const removeBox = h("div", {});
  const staysBox = h("div", {});
  const startBtn = tbutton(confirmLabel(p), { primary: true, onclick: () => on.start(withPawnio, withBackup) });
  const render = () => {
    const work = hasWork(p, withPawnio);
    replaceChildren(
      removeBox,
      h("div", { class: "report-label" }, "Wird entfernt"),
      work ? list(removeLines(p, withPawnio)) : h("p", { class: "dim" }, "Auf diesem PC gibt es keine Spuren dieser Sys-Conf, die Sys-Conf selbst entfernen darf."),
    );
    replaceChildren(staysBox, h("div", { class: "report-label" }, "Bleibt"), list(staysLines(p, withBackup, pv.account)));
    startBtn.disabled = !work;
  };

  const acc = accountHint(pv);
  const hint = pawnioHint(p, PAWNIO_SHARED_HINT);
  const main = h(
    "div",
    { class: "sheet-main uninstall-sheet" },
    h("div", { class: "sheet-title" }, "Sys-Conf entfernen?"),
    h("p", {}, h("strong", {}, "Erkannt: "), MODE_TEXT[p.mode], h("br"), `Nur für das Konto ${pv.account || "des aktuellen Benutzers"}.`),
    acc ? h("p", { class: "sheet-warn" }, icon("warning"), acc) : null,
    h("p", { class: "sheet-warn" }, icon("warning"), h("span", {}, h("strong", {}, WINDOWS_STAYS), " ", linkButton("Vorher ansehen", on.showPower, "Modul Leistung: Verlauf und Rückgängig"))),
    p.pawnio
      ? h(
          "div",
          { class: "uninstall-option" },
          checkbox("PawnIO ebenfalls deinstallieren", withPawnio, (v) => {
            withPawnio = v;
            render();
          }),
          h("div", { class: "dim small" }, hint),
        )
      : null,
    p.backupOffered && pv.backupFiles > 0
      ? h(
          "div",
          { class: "uninstall-option" },
          checkbox("Eigene Presets und Protokoll als Kopie behalten", withBackup, (v) => {
            withBackup = v;
            render();
          }),
          h("div", { class: "dim small" }, `${pv.backupFiles} ${pv.backupFiles === 1 ? "Datei" : "Dateien"} → „Dokumente\\Sys-Conf Sicherung <Datum>“`),
        )
      : null,
    removeBox,
    staysBox,
    p.exitAfter ? h("p", { class: "dim small" }, "Danach beendet sich Sys-Conf.") : null,
    h("div", { class: "dialog-actions" }, tbutton("Abbrechen", { onclick: on.cancel }), startBtn),
  );
  render();
  return main;
}

/** Ergebnis-Sheet (auch für die Galerie). */
export function uninstallResultContent(r: UninstallResult, on: { finish: () => void; openFolder: () => void; close: () => void }): HTMLElement {
  const actions: HTMLElement[] = [];
  if (r.outcome === "done" && r.mode === "loose") actions.push(tbutton("Ordner öffnen", { onclick: on.openFolder, title: "Ordner mit sys-conf.exe – nach dem Beenden von Hand löschen" }));
  // Wurde etwas gelöscht, das Sys-Conf gerade benutzt, gibt es nur noch „Beenden“ (sonst
  // schriebe die laufende App ihre Daten gleich wieder).
  if (r.exitAfter) actions.push(tbutton("Sys-Conf beenden", { primary: true, onclick: on.finish }));
  else actions.push(tbutton("Fertig", { primary: true, onclick: on.close }));
  return h(
    "div",
    { class: "sheet-main uninstall-sheet" },
    h("div", { class: "sheet-title" }, resultTitle(r)),
    h("p", { class: r.outcome === "aborted" ? "tag-err" : "" }, r.message),
    r.steps.length
      ? h(
          "ul",
          { class: "sheet-list uninstall-steps" },
          ...r.steps.map((s) => h("li", {}, statusDot(s.ok ? "ok" : "err"), " ", s.label, s.detail ? h("span", { class: "dim" }, ` – ${s.detail}`) : null)),
        )
      : null,
    r.backupDir ? h("p", {}, h("strong", {}, "Sicherung: "), r.backupDir) : null,
    r.stays.length ? h("div", {}, h("div", { class: "report-label" }, "Bleibt"), list(r.stays)) : null,
    h("div", { class: "dialog-actions" }, ...actions),
  );
}

let open = false;

export async function openUninstallSheet(): Promise<void> {
  if (open) return;
  let pv: UninstallPreview;
  try {
    pv = await backend.uninstallPreview();
  } catch (e) {
    status(`Sys-Conf entfernen: ${errorText(e)}`, "error");
    return;
  }
  open = true;
  await new Promise<void>((resolve) => {
    let busy = false;
    let locked = false; // nach erfolgreichem Löschen: nur noch „Beenden“
    const close = () => {
      document.removeEventListener("keydown", onKey, true);
      offProgress();
      backdrop.remove();
      open = false;
      resolve();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (!busy && !locked) close();
      }
    };
    const swap = (next: HTMLElement) => {
      main.replaceWith(next);
      main = next;
    };

    const bar = progress(0, { label: "Fortschritt" });
    bar.classList.add("indeterminate");
    const text = h("span", { class: "dim small" }, "Bitte warten …");
    const offProgress = events.uninstallProgress.on((t) => (text.textContent = t));

    async function start(pawnio: boolean, backup: boolean): Promise<void> {
      busy = true;
      swap(h("div", { class: "sheet-main" }, h("div", { class: "sheet-title" }, "Sys-Conf wird entfernt"), h("div", { class: "report-progress" }, bar, text)));
      let r: UninstallResult;
      try {
        r = await backend.uninstallRun(pawnio, backup);
      } catch (e) {
        r = { outcome: "aborted", message: errorText(e), steps: [], stays: [], backupDir: null, exitAfter: false, mode: pv.plan.mode };
      }
      busy = false;
      locked = r.exitAfter;
      status(r.message, r.outcome === "done" ? "ok" : "error");
      swap(
        uninstallResultContent(r, {
          finish: () => void backend.uninstallFinish().catch((e) => status(errorText(e), "error")),
          openFolder: () => void backend.uninstallOpenFolder().catch((e) => status(errorText(e), "error")),
          close,
        }),
      );
      (main.querySelector(".btn-default") as HTMLElement | null)?.focus();
    }

    let main = uninstallSheetContent(pv, {
      start: (a, b) => void start(a, b),
      cancel: close,
      showPower: () => {
        close();
        nav.show("power");
      },
    });
    const box = h("div", { class: "sheet sheet-wide", role: "dialog", "aria-modal": "true", "aria-label": "Sys-Conf entfernen" }, h("div", { class: "sheet-icon ic-dark" }, icon("warning")), main);
    const backdrop = h("div", { class: "dialog-backdrop" }, box);
    backdrop.addEventListener("mousedown", (e) => {
      if (e.target === backdrop && !busy && !locked) close();
    });
    document.addEventListener("keydown", onKey, true);
    document.body.append(backdrop);
    // Gefährliche Aktion: Fokus zuerst auf „Abbrechen“
    (main.querySelector(".dialog-actions button") as HTMLElement | null)?.focus();
  });
}
