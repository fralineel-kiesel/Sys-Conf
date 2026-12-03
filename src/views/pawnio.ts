// PawnIO – optionale Komponente für die CPU-Temperatur (Etappe 2, Stufe B).
//
// * Karte mit dem Zustand (nicht installiert · bereit · nur mit Adminrechten · Neustart nötig ·
//   installiert aber nicht nutzbar · läuft gerade). Temps zeigt sie nur, wenn sie etwas zu
//   sagen hat; in den Einstellungen steht sie immer.
// * Installations-Sheet: erklärt, was passiert, und lädt erst auf den blauen Knopf hin
//   herunter. Prüfung (SHA-256 + Signatur) und Start (UAC) macht nur das Backend.
// * Deinstallieren nur, wenn Sys-Conf PawnIO selbst installiert hat.
import { backend, errorText } from "../api";
import { events } from "../events";
import { CPU_ADMIN_TEXT, CPU_ADMIN_TITLE, PAWNIO_COMPANY_HINT, PAWNIO_SHARED_HINT, pawnioPhaseText, pawnioStateText } from "../tempsutil";
import { state as appState } from "../state";
import { restartAsAdminNow } from "../ui/admin";
import type { PawnioProgress, PawnioResult, PawnioStatus } from "../temptypes";
import { h, replaceChildren } from "../ui/dom";
import { icon } from "../ui/icons";
import { confirmDialog } from "../ui/modal";
import { status } from "../ui/statusbar";
import { kvRow, linkButton, needsAdmin, noticeBox, progress, statusText, tbutton } from "../ui/widgets";

// --- Gemeinsamer Zustand ---------------------------------------------------------------

let current: PawnioStatus | null = null;
let lastProgress: PawnioProgress | null = null;
const listeners = new Set<(s: PawnioStatus) => void>();

/** Über Zustandswechsel informiert werden (Karten, Temps). Gibt die Abmeldung zurück. */
export function onPawnioChange(fn: (s: PawnioStatus) => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** Zustand neu vom Backend holen und alle Karten aktualisieren. */
export async function refreshPawnio(): Promise<PawnioStatus | null> {
  try {
    current = await backend.pawnioStatus();
  } catch (err) {
    status(`PawnIO: ${errorText(err)}`, "error");
    return current;
  }
  if (current.state !== "busy") lastProgress = null;
  for (const fn of listeners) fn(current);
  return current;
}

events.pawnioProgress.on((p) => {
  lastProgress = p;
  if (current && current.state !== "busy") {
    current = { ...current, state: "busy" };
  }
  if (current) for (const fn of listeners) fn(current);
});

export const pawnioInfo = (): void => void backend.pawnioOpenInfo().catch((err) => status(errorText(err), "error"));

/** Knopf „PawnIO installieren …“ (Prozessor-Karte, Karte, Galerie). */
export function installButton(): HTMLButtonElement {
  return tbutton("PawnIO installieren …", { onclick: () => void openInstallSheet() });
}

/**
 * Hinweisfläche „Für die CPU-Temperatur fehlen Adminrechte“ (Prozessor-Karte, Kühlungs-Check,
 * Galerie). Der blaue Knopf startet Sys-Conf als Administrator neu – die UAC-Abfrage von
 * Windows ist die Bestätigung; danach landet man wieder auf `view` (Standard: Temps).
 * `extra` = zusätzlicher Satz (z. B. „Der Kühlungs-Check braucht die CPU-Temperatur.“).
 */
export function adminTempNotice(view = "temps", extra?: string): HTMLElement {
  return noticeBox({
    title: CPU_ADMIN_TITLE,
    text: extra ? `${CPU_ADMIN_TEXT} ${extra}` : CPU_ADMIN_TEXT,
    icon: "shield",
    actions: [tbutton("Als Administrator neu starten", { primary: true, icon: "shield", onclick: () => void restartAsAdminNow(view) })],
  });
}

// --- Karte -------------------------------------------------------------------------------

/** Inhalt der Karte für einen Zustand (auch für die Galerie). */
export function pawnioCardBody(s: PawnioStatus, progressNow: PawnioProgress | null = null): HTMLElement {
  const st = pawnioStateText(s.state);
  const body = h("div", { class: "pawnio-body" });
  const lines: (HTMLElement | null)[] = [kvRow("Zustand", statusText(st.kind, st.text))];

  if (s.state === "busy") {
    const p = progressNow ? pawnioPhaseText(progressNow) : { text: "Bitte warten …", fraction: null };
    lines.push(
      h(
        "div",
        { class: "pawnio-progress" },
        progress(p.fraction ?? 0, { label: "Fortschritt", inline: true }),
        h("span", { class: "dim small" }, p.text),
        tbutton("Abbrechen", { small: true, onclick: () => void backend.pawnioCancel(), title: "Wirkt beim Herunterladen; ein laufender Installer läuft zu Ende." }),
      ),
    );
    replaceChildren(body, ...lines);
    return body;
  }

  if (s.version) lines.push(kvRow("Version", s.version));
  if (s.state !== "missing") {
    lines.push(kvRow("Installiert von", s.installedBySysconf ? "Sys-Conf" : h("span", { class: "dim" }, "einem anderen Programm oder von Hand")));
  }
  if (s.message) lines.push(h("p", { class: s.state === "error" ? "info-note tag-err" : "info-note" }, s.message));
  if (s.state === "admin") lines.push(needsAdmin());
  if (s.state === "missing") {
    lines.push(
      h("p", { class: "info-note" }, "Optional. Macht die CPU-Temperatur sichtbar. Wird nur auf ausdrücklichen Klick heruntergeladen und installiert."),
    );
  }

  const actions: HTMLElement[] = [tbutton("Mehr erfahren", { onclick: pawnioInfo })];
  if (s.state === "missing") actions.push(installButton());
  else if (s.uninstallAvailable) {
    if (s.installedBySysconf) actions.push(tbutton("Deinstallieren …", { onclick: () => void uninstallPawnio() }));
    else {
      // Nicht von uns installiert → wir entfernen es auch nicht (andere Programme brauchen es evtl.)
      const b = tbutton("Nicht von Sys-Conf installiert", { title: `Deinstallieren über Windows → Apps. ${PAWNIO_SHARED_HINT}` });
      b.disabled = true;
      actions.push(b);
    }
  }
  lines.push(h("div", { class: "panel-actions" }, ...actions));
  replaceChildren(body, ...lines);
  return body;
}

/** Lebende Karte: aktualisiert sich bei jedem Zustandswechsel. */
export function pawnioCard(host: HTMLElement): { refresh(): Promise<void>; dispose(): void } {
  const render = (s: PawnioStatus) => replaceChildren(host, pawnioCardBody(s, lastProgress));
  const off = onPawnioChange(render);
  if (current) render(current);
  return {
    refresh: async () => {
      await refreshPawnio();
    },
    dispose: () => void off(),
  };
}

// --- Installations-Sheet -----------------------------------------------------------------

let sheetOpen = false;

/** Ergebnis in die Statusleiste. */
function report(r: PawnioResult): void {
  status(r.message, r.outcome === "done" ? "ok" : r.outcome === "failed" ? "error" : "info");
}

export async function openInstallSheet(): Promise<void> {
  if (sheetOpen) return;
  sheetOpen = true;
  const s = (await refreshPawnio()) ?? current;
  try {
    await showInstallSheet(s);
  } finally {
    sheetOpen = false;
    await refreshPawnio();
  }
}

/** Das Sheet selbst (auch für die Galerie: `demo` startet nichts). */
export function installSheetContent(s: PawnioStatus | null, onStart: (local: boolean) => void, onCancel: () => void): HTMLElement {
  const version = s?.pinnedVersion ?? "";
  const startBtn = tbutton("Herunterladen und installieren", { primary: true, onclick: () => onStart(false) });
  const localBtn = s?.localInstaller
    ? tbutton("Lokale Datei verwenden", { onclick: () => onStart(true), title: "PawnIO_setup.exe neben sys-conf.exe – wird genauso geprüft" })
    : null;
  return h(
    "div",
    { class: "sheet-main" },
    h("div", { class: "sheet-title" }, "PawnIO installieren?"),
    h(
      "p",
      {},
      "PawnIO ist eine kostenlose, quelloffene Komponente von namazso. Sie bringt einen signierten Kernel-Treiber mit, über den Sys-Conf die Temperatur " +
        "direkt im Prozessor liest – nur lesen, nur fest eingetragene Register.",
    ),
    h(
      "ul",
      { class: "sheet-list" },
      h("li", {}, `Sys-Conf lädt den offiziellen Installer${version ? ` (Version ${version})` : ""} von GitHub (namazso/PawnIO.Setup) und prüft Prüfsumme und Signatur, bevor er startet.`),
      h("li", {}, "Windows fragt nach Administratorrechten (UAC)."),
      h("li", {}, "Zum Auslesen der Temperatur muss Sys-Conf als Administrator laufen."),
      h("li", {}, "Ein Virenschutz kann nachfragen oder warnen – bei Treibern ist das üblich."),
      h("li", {}, "Lässt sich jederzeit wieder entfernen (Einstellungen oder Windows → Apps)."),
    ),
    h("p", { class: "sheet-warn" }, icon("warning"), h("strong", {}, PAWNIO_COMPANY_HINT)),
    h("p", { class: "dim small" }, "Mehr dazu auf der offiziellen Seite: ", linkButton("pawnio.eu", pawnioInfo)),
    h("div", { class: "dialog-actions" }, tbutton("Abbrechen", { onclick: onCancel }), localBtn, startBtn),
  );
}

function showInstallSheet(s: PawnioStatus | null): Promise<void> {
  return new Promise((resolve) => {
    let busy = false;
    const close = () => {
      document.removeEventListener("keydown", onKey, true);
      offProgress();
      backdrop.remove();
      resolve();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) {
        e.preventDefault();
        close();
      }
    };

    let main = installSheetContent(s, (local) => void start(local), close);
    const box = h("div", { class: "sheet sheet-wide", role: "dialog", "aria-modal": "true", "aria-label": "PawnIO installieren" }, h("div", { class: "sheet-icon ic-dark" }, icon("shield")), main);
    const backdrop = h("div", { class: "dialog-backdrop" }, box);
    backdrop.addEventListener("mousedown", (e) => {
      if (e.target === backdrop && !busy) close();
    });

    // Fortschritt
    const bar = progress(0, { label: "Fortschritt" });
    const text = h("span", { class: "dim small" }, "Bitte warten …");
    const offProgress = events.pawnioProgress.on((p) => {
      const t = pawnioPhaseText(p);
      text.textContent = t.text;
      (bar.querySelector(".progress-fill") as HTMLElement).style.width = `${Math.round((t.fraction ?? 0) * 100)}%`;
      bar.classList.toggle("indeterminate", t.fraction === null);
    });

    const swap = (next: HTMLElement) => {
      main.replaceWith(next);
      main = next;
    };
    const finish = (title: string, message: string, kind: "ok" | "warn" | "err") => {
      const done = tbutton("Fertig", { primary: true, onclick: close });
      swap(h("div", { class: "sheet-main" }, h("div", { class: "sheet-title" }, title), h("p", { class: kind === "err" ? "tag-err" : "" }, message), h("div", { class: "dialog-actions" }, done)));
      done.focus();
    };

    async function start(local: boolean): Promise<void> {
      busy = true;
      const cancelBtn = tbutton("Abbrechen", { onclick: () => void backend.pawnioCancel(), title: "Wirkt beim Herunterladen; ein laufender Installer läuft zu Ende." });
      swap(h("div", { class: "sheet-main" }, h("div", { class: "sheet-title" }, "PawnIO wird installiert"), h("div", { class: "report-progress" }, bar, text), h("div", { class: "dialog-actions" }, cancelBtn)));
      try {
        const r = await backend.pawnioInstall(local);
        report(r);
        if (r.outcome === "done")
          finish(
            "PawnIO ist installiert",
            appState.isAdmin
              ? "Die CPU-Temperatur erscheint jetzt auf der Seite Temps."
              : "Zum Auslesen der Temperatur muss Sys-Conf noch als Administrator laufen – die Seite Temps bietet den Neustart an.",
            "ok",
          );
        else if (r.outcome === "rebootRequired") finish("Neustart nötig", r.message, "warn");
        else if (r.outcome === "cancelled") finish("Abgebrochen", "Es wurde nichts installiert.", "warn");
        else finish("Installation gescheitert", r.message, "err");
      } catch (err) {
        const msg = errorText(err);
        status(`PawnIO: ${msg}`, msg.startsWith("Abgebrochen") ? "info" : "error");
        finish(msg.startsWith("Abgebrochen") ? "Abgebrochen" : "Nicht installiert", msg.startsWith("Abgebrochen") ? "Es wurde nichts installiert." : msg, msg.startsWith("Abgebrochen") ? "warn" : "err");
      } finally {
        busy = false;
        void refreshPawnio(); // Karten sofort auf den neuen Zustand (nicht erst beim Schliessen)
      }
    }

    document.addEventListener("keydown", onKey, true);
    document.body.append(backdrop);
    (main.querySelector(".btn-default") as HTMLElement | null)?.focus();
  });
}

// --- Deinstallieren ----------------------------------------------------------------------

export async function uninstallPawnio(): Promise<void> {
  const ok = await confirmDialog({
    title: "PawnIO deinstallieren?",
    message: `Danach zeigt Sys-Conf keine CPU-Temperatur mehr. ${PAWNIO_SHARED_HINT} Windows fragt nach Administratorrechten.`,
    confirmText: "Deinstallieren",
    danger: true,
  });
  if (!ok) return;
  try {
    report(await backend.pawnioUninstall());
  } catch (err) {
    status(`PawnIO: ${errorText(err)}`, "error");
  }
  await refreshPawnio();
}
