// Reparaturen im Modul Checks (Etappe 7, Sicherheitsregel 22) – genau drei:
//   A) Temp-Dateien löschen (Befund „Freier Platz“)  B) Windows-Firewall einschalten (Befund „Firewall“)
//   C) Systemdateien: DISM, dann SFC (Befund „Abstürze“)
// Ablauf jeder Reparatur: erklärendes Sheet → Bestätigung → Fortschritt → Ergebnis → Befund neu
// prüfen. Den Protokolleintrag schreibt das Backend. Nie automatisch, nie während einer Prüfung.
// Das Frontend schickt höchstens Häkchen – Pfade, Programme und Argumente stehen in repair.rs.
import { backend, errorText } from "../../api";
import { checks } from "../../checkstore";
import { STATUS_LABEL, statusKind } from "../../checksutil";
import { events } from "../../events";
import {
  appendOutput,
  CLOSE_WARNING,
  countText,
  DISM_CMD,
  fmtSize,
  FW_STATE_LABEL,
  fwEnableText,
  REPAIRS,
  SFC_CMD,
  SYSFILES_POINTS,
  TEMP_ACK,
  TEMP_RULE,
  tempAccountHint,
  tempCanRun,
  tempTotal,
  type FwPlan,
  type RepairId,
  type SysfilesResult,
  type TempPreview,
} from "../../repairutil";
import { state } from "../../state";
import { askRestartAsAdmin } from "../../ui/admin";
import { h, replaceChildren } from "../../ui/dom";
import { icon, type IconName } from "../../ui/icons";
import { confirmDialog } from "../../ui/modal";
import { status } from "../../ui/statusbar";
import { adminBadge, checkbox, clipValue, panel, progress, statusDot, statusText, tbutton } from "../../ui/widgets";

/** Darf gerade repariert werden? (nicht während einer Prüfung, nur eine Reparatur gleichzeitig) */
let open = false;
function blocked(): boolean {
  if (open) return true;
  if (checks.running()) {
    status("Bitte warten, bis die Prüfung fertig ist – Reparaturen laufen nie während einer Prüfung.");
    return true;
  }
  return false;
}

// --- Sheet-Gerüst ---------------------------------------------------------------------------

interface Host {
  set(el: HTMLElement): void;
  close(): void;
  busy(b: boolean): void;
}

function host(label: string, ic: IconName, done: () => void): Host {
  let busy = false;
  let main: HTMLElement = h("div", { class: "sheet-main" }, h("div", { class: "sheet-title" }, label), h("p", { class: "dim" }, "Wird gelesen …"));
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      if (!busy) close();
    }
  };
  const box = h("div", { class: "sheet sheet-wide", role: "dialog", "aria-modal": "true", "aria-label": label }, h("div", { class: "sheet-icon ic-dark" }, icon(ic)), main);
  const backdrop = h("div", { class: "dialog-backdrop" }, box);
  backdrop.addEventListener("mousedown", (e) => {
    if (e.target === backdrop && !busy) close();
  });
  function close(): void {
    document.removeEventListener("keydown", onKey, true);
    backdrop.remove();
    open = false;
    done();
  }
  document.addEventListener("keydown", onKey, true);
  document.body.append(backdrop);
  open = true;
  return {
    set(el) {
      main.replaceWith(el);
      main = el;
      // Bestätigung: Fokus zuerst auf „Abbrechen“ (erster Knopf); Ergebnis: auf den einzigen Knopf
      (el.querySelector(".dialog-actions button") as HTMLElement | null)?.focus();
    },
    close,
    busy(b) {
      busy = b;
    },
  };
}

const actions = (...b: (HTMLElement | null)[]) => h("div", { class: "dialog-actions" }, ...b);
const title = (t: string) => h("div", { class: "sheet-title" }, t);
const working = (t: string, sub: string) => {
  const bar = progress(0, { label: "Fortschritt" });
  bar.classList.add("indeterminate");
  return h("div", { class: "sheet-main" }, title(t), h("div", { class: "report-progress" }, bar, h("span", { class: "dim small" }, sub)));
};

/** Ohne Adminrechte: erklären + Neustart anbieten (nie abstürzen, nie still überspringen). */
function adminView(t: string, text: string, close: () => void): HTMLElement {
  return h(
    "div",
    { class: "sheet-main" },
    title(t),
    h("p", {}, text),
    h("p", { class: "sheet-warn" }, adminBadge(), "Dafür muss Sys-Conf als Administrator laufen."),
    actions(
      tbutton("Abbrechen", { onclick: close }),
      tbutton("Als Administrator neu starten …", { primary: true, onclick: () => (close(), void askRestartAsAdmin(undefined, "checks")) }),
    ),
  );
}

/** Ergebnis + „Befund neu geprüft“ (nach jeder Reparatur). */
async function resultView(t: string, message: string, ok: boolean, rows: HTMLElement | null, findingId: string, close: () => void): Promise<HTMLElement> {
  const recheck = h("p", { class: "dim small" }, "Befund wird neu geprüft …");
  const el = h("div", { class: "sheet-main" }, title(t), h("p", { class: ok ? "" : "tag-err" }, message), rows, recheck, actions(tbutton("Fertig", { primary: true, onclick: close })));
  void checks
    .recheck(findingId)
    .then((list) => {
      const f = list[0];
      replaceChildren(recheck, f ? h("span", {}, "Befund neu geprüft: ", statusText(statusKind(f.status), STATUS_LABEL[f.status]), ` – ${f.value}`) : "Befund neu geprüft.");
    })
    .catch((e) => replaceChildren(recheck, `Neu prüfen ging nicht: ${errorText(e)}`));
  return el;
}

const rowList = (rows: { label: string; ok: boolean; detail: string | null }[]) =>
  h("ul", { class: "sheet-list uninstall-steps" }, ...rows.map((r) => h("li", {}, statusDot(r.ok ? "ok" : "err"), " ", r.label, r.detail ? h("span", { class: "dim" }, ` – ${r.detail}`) : null)));

// --- A) Temp-Dateien ------------------------------------------------------------------------

/** Bestätigungs-Sheet (auch für die Galerie). */
export function tempSheetContent(p: TempPreview, on: { start: (recycle: boolean) => void; cancel: () => void }): HTMLElement {
  let ack = false;
  let recycle = false;
  const total = tempTotal(p);
  const startBtn = tbutton("Endgültig löschen", { primary: true, onclick: () => on.start(recycle) });
  const sync = () => (startBtn.disabled = !tempCanRun(p, ack, recycle));
  const hint = tempAccountHint(p);
  const rb = p.recycle && p.recycle.bytes > 0 ? p.recycle : null;
  const el = h(
    "div",
    { class: "sheet-main repair-sheet" },
    title("Temp-Dateien löschen?"),
    h("p", {}, TEMP_RULE),
    hint ? h("p", { class: "sheet-warn" }, icon("warning"), hint) : null,
    h(
      "div",
      { class: "repair-roots" },
      ...p.roots.map((r) => h("div", { class: "repair-root" }, h("div", {}, h("strong", {}, r.label), h("span", { class: "dim" }, ` – ${countText(r.count)}`)), clipValue(r.path, { copy: true }))),
    ),
    p.admin ? null : h("p", { class: "dim small" }, "Mit Adminrechten käme der Temp-Ordner von Windows dazu."),
    total.files === 0 ? h("p", { class: "dim" }, "Im Moment gibt es keine Temp-Dateien, die älter als 7 Tage sind.") : null,
    h(
      "div",
      { class: "uninstall-option" },
      checkbox(TEMP_ACK, false, (v) => {
        ack = v;
        sync();
      }),
    ),
    rb
      ? h(
          "div",
          { class: "uninstall-option" },
          checkbox(`Zusätzlich den Papierkorb leeren (${fmtSize(rb.bytes)}, ${rb.items} ${rb.items === 1 ? "Element" : "Elemente"})`, false, (v) => {
            recycle = v;
            sync();
          }),
          h("div", { class: "dim small" }, "Papierkorb dieses Kontos auf allen Laufwerken. Danach lässt sich nichts mehr wiederherstellen."),
        )
      : null,
    actions(tbutton("Abbrechen", { onclick: on.cancel }), startBtn),
  );
  sync();
  return el;
}

export async function openTempRepair(): Promise<void> {
  if (blocked()) return;
  const s = host("Temp-Dateien löschen", "folder", () => {});
  let p: TempPreview;
  try {
    s.set(working("Temp-Dateien werden gezählt", "Nur Dateien älter als 7 Tage …"));
    s.busy(true);
    p = await backend.repairTempScan();
  } catch (e) {
    s.busy(false);
    s.set(h("div", { class: "sheet-main" }, title("Nicht möglich"), h("p", { class: "tag-err" }, errorText(e)), actions(tbutton("Fertig", { primary: true, onclick: s.close }))));
    return;
  }
  s.busy(false);
  s.set(
    tempSheetContent(p, {
      cancel: s.close,
      start: (recycle) =>
        void (async () => {
          s.busy(true);
          s.set(working("Temp-Dateien werden gelöscht", "Gesperrte Dateien werden übersprungen …"));
          try {
            const r = await backend.repairTempRun(true, recycle);
            status(r.message, "ok", "checks");
            s.busy(false);
            s.set(await resultView("Temp-Dateien gelöscht", r.message, true, null, "free-space", s.close));
          } catch (e) {
            s.busy(false);
            s.set(h("div", { class: "sheet-main" }, title("Nicht gelöscht"), h("p", { class: "tag-err" }, errorText(e)), actions(tbutton("Fertig", { primary: true, onclick: s.close }))));
          }
        })(),
    }),
  );
}

// --- B) Firewall -------------------------------------------------------------------------------

export function firewallSheetContent(p: FwPlan, on: { start: () => void; cancel: () => void }): HTMLElement {
  const list = h(
    "ul",
    { class: "sheet-list uninstall-steps" },
    ...p.profiles.map((x) => h("li", {}, statusDot(x.state === "on" ? "ok" : x.state === "off" ? "err" : "off"), ` ${x.label}: ${FW_STATE_LABEL[x.state]}`)),
  );
  if (!p.offer)
    return h("div", { class: "sheet-main repair-sheet" }, title("Windows-Firewall"), list, h("p", {}, p.reason ?? "Nichts zu tun."), actions(tbutton("Schliessen", { primary: true, onclick: on.cancel })));
  return h(
    "div",
    { class: "sheet-main repair-sheet" },
    title("Windows-Firewall einschalten?"),
    list,
    h("p", {}, `Sys-Conf schaltet die Windows-Firewall ein für: ${fwEnableText(p)}. Bereits eingeschaltete Profile und alle Regeln bleiben, wie sie sind.`),
    h("p", { class: "dim small" }, "Über die Windows-Schnittstelle der Firewall; danach liest Sys-Conf den Zustand zurück. Ausschalten kann Sys-Conf nicht."),
    h("p", { class: "sheet-warn" }, icon("warning"), "Auf Firmengeräten zuerst mit der IT abklären."),
    actions(tbutton("Abbrechen", { onclick: on.cancel }), tbutton("Firewall einschalten", { primary: true, onclick: on.start })),
  );
}

export async function openFirewallRepair(): Promise<void> {
  if (blocked()) return;
  const s = host("Windows-Firewall einschalten", "shield", () => {});
  let p: FwPlan;
  try {
    p = await backend.repairFirewallPreview();
  } catch (e) {
    s.set(h("div", { class: "sheet-main" }, title("Nicht möglich"), h("p", { class: "tag-err" }, errorText(e)), actions(tbutton("Fertig", { primary: true, onclick: s.close }))));
    return;
  }
  if (p.offer && (p.needsAdmin || !state.isAdmin)) {
    s.set(adminView("Windows-Firewall einschalten", `Ausgeschaltet: ${fwEnableText(p)}. Einschalten kann nur ein Administrator.`, s.close));
    return;
  }
  s.set(
    firewallSheetContent(p, {
      cancel: s.close,
      start: () =>
        void (async () => {
          s.busy(true);
          s.set(working("Firewall wird eingeschaltet", "Danach wird zurückgelesen …"));
          try {
            const r = await backend.repairFirewallRun();
            const ok = r.rows.every((x) => x.ok);
            status(r.message, ok ? "ok" : "error", "checks");
            s.busy(false);
            s.set(await resultView(ok ? "Firewall eingeschaltet" : "Nicht alles eingeschaltet", r.message, ok, rowList(r.rows), "firewall", s.close));
          } catch (e) {
            s.busy(false);
            s.set(h("div", { class: "sheet-main" }, title("Nicht eingeschaltet"), h("p", { class: "tag-err" }, errorText(e)), actions(tbutton("Fertig", { primary: true, onclick: s.close }))));
          }
        })(),
    }),
  );
}

// --- C) Systemdateien (DISM, dann SFC) -----------------------------------------------------------

export function sysfilesSheetContent(on: { start: () => void; cancel: () => void }): HTMLElement {
  return h(
    "div",
    { class: "sheet-main repair-sheet" },
    title("Systemdateien prüfen und reparieren?"),
    h("p", {}, "Sys-Conf startet nacheinander zwei Werkzeuge von Windows, unsichtbar im Hintergrund:"),
    h("ol", { class: "sheet-list" }, h("li", {}, h("code", {}, DISM_CMD), " – repariert den Komponentenspeicher, aus dem Windows Systemdateien wiederherstellt."), h("li", {}, h("code", {}, SFC_CMD), " – prüft die Systemdateien und ersetzt beschädigte.")),
    h("ul", { class: "sheet-list" }, ...SYSFILES_POINTS.map((t) => h("li", {}, t))),
    h("p", { class: "dim small" }, "Hilft gegen beschädigte Windows-Dateien – nicht gegen defekte Hardware oder Treiber. Abstürze können andere Gründe haben."),
    actions(tbutton("Abbrechen", { onclick: on.cancel }), tbutton("DISM und SFC starten", { primary: true, onclick: on.start })),
  );
}

/** Laufende Reparatur: Ausgabe + Schritt + „Nach DISM abbrechen“ (auch für die Galerie). */
export function sysfilesRunning(): { el: HTMLElement; push(phase: "dism" | "sfc", text: string): void; cancelBtn: HTMLButtonElement } {
  let lines: string[] = [];
  let phase: "dism" | "sfc" = "dism";
  const step = h("div", {}, "Schritt 1 von 2: DISM");
  const pre = h("pre", { class: "repair-output", "aria-live": "off" });
  const cancelBtn = tbutton("Nach DISM abbrechen", { title: "DISM läuft zu Ende; SFC startet dann nicht. Ein laufendes Programm beendet Sys-Conf nie." });
  const bar = progress(0, { label: "Fortschritt" });
  bar.classList.add("indeterminate");
  const el = h(
    "div",
    { class: "sheet-main repair-sheet" },
    title("Systemdateien werden repariert"),
    h("div", { class: "report-progress" }, bar, step),
    pre,
    h("p", { class: "dim small" }, "Bitte Sys-Conf offen lassen. Das dauert meist 15 bis 45 Minuten."),
    actions(cancelBtn),
  );
  return {
    el,
    cancelBtn,
    push(p, text) {
      if (p !== phase) {
        phase = p;
        lines = [];
        step.textContent = "Schritt 2 von 2: SFC";
        cancelBtn.disabled = true;
      }
      lines = appendOutput(lines, text);
      pre.textContent = lines.join("\n");
      pre.scrollTop = pre.scrollHeight;
    },
  };
}

function sysfilesResultRows(r: SysfilesResult): HTMLElement {
  const rows = [r.dism, r.sfc].filter((x) => x !== null).map((t) => ({ label: t!.message, ok: t!.kind !== "failed", detail: null }));
  return rowList(rows);
}

export async function openSysfilesRepair(): Promise<void> {
  if (blocked()) return;
  const s = host("Systemdateien reparieren", "wrench", () => {});
  if (!state.isAdmin) {
    s.set(adminView("Systemdateien prüfen und reparieren", "DISM und SFC brauchen Administratorrechte.", s.close));
    return;
  }
  s.set(
    sysfilesSheetContent({
      cancel: s.close,
      start: () =>
        void (async () => {
          s.busy(true);
          const run = sysfilesRunning();
          run.cancelBtn.addEventListener("click", () => {
            run.cancelBtn.disabled = true;
            run.cancelBtn.textContent = "SFC wird nicht gestartet";
            void backend.repairSysfilesCancel();
          });
          const off = events.repairOutput.on((c) => run.push(c.phase, c.text));
          s.set(run.el);
          try {
            const r = await backend.repairSysfilesRun();
            const ok = !r.cancelled && r.dism?.kind !== "failed";
            status(r.message, ok ? "ok" : "info", "checks");
            s.busy(false);
            s.set(await resultView(r.cancelled ? "Nach DISM abgebrochen" : "DISM und SFC abgeschlossen", r.message, ok || r.cancelled, sysfilesResultRows(r), "crashes", s.close));
          } catch (e) {
            s.busy(false);
            s.set(h("div", { class: "sheet-main" }, title("Nicht gestartet"), h("p", { class: "tag-err" }, errorText(e)), actions(tbutton("Fertig", { primary: true, onclick: s.close }))));
          } finally {
            off();
          }
        })(),
    }),
  );
}

// --- Einstieg: Knopf am Befund, Karte „Reparaturen“, Warnung beim Schliessen ---------------------

const OPEN: Record<RepairId, () => Promise<void>> = { temp: openTempRepair, firewall: openFirewallRepair, sysfiles: openSysfilesRepair };

export function openRepair(id: RepairId): void {
  void OPEN[id]();
}

/** Knopf in „Was tun“ eines Befunds. */
export function repairButton(id: RepairId): HTMLButtonElement {
  const r = REPAIRS.find((x) => x.id === id)!;
  return tbutton(r.button, { small: true, icon: "wrench", onclick: () => openRepair(id) });
}

/** Eingeklappte Karte „Reparaturen“ unten im Modul. */
export function createRepairsCard(): HTMLElement {
  let expanded = false;
  const toggle = h("button", { class: "disclosure", type: "button", "aria-expanded": "false" }, icon("triangle"), "REPARATUREN");
  const p = panel(toggle, { cls: "chk-card chk-repairs" });
  const body = h(
    "div",
    { class: "chk-list" },
    h("p", { class: "dim small" }, "Drei Reparaturen, jede nur auf Klick mit Bestätigung. Sys-Conf zeigt vorher genau, was passiert, und prüft den Befund danach neu."),
    ...REPAIRS.map((r) =>
      h(
        "div",
        { class: "repair-row" },
        h("div", { class: "repair-text" }, h("div", { class: "chk-title" }, r.title, r.admin ? h("span", {}, " ", adminBadge()) : null), h("div", { class: "dim small" }, r.text)),
        tbutton(r.button, { small: true, icon: "wrench", onclick: () => openRepair(r.id) }),
      ),
    ),
  );
  p.body.append(body);
  p.body.hidden = true;
  toggle.addEventListener("click", () => {
    expanded = !expanded;
    toggle.setAttribute("aria-expanded", String(expanded));
    p.body.hidden = !expanded;
  });
  return p.el;
}

/** Fenster schliessen, während DISM/SFC läuft: nachfragen (das Backend hat das Schliessen angehalten). */
export function initRepairCloseWarning(): void {
  events.repairCloseWarning.on(() => {
    void confirmDialog({ title: "Reparatur läuft noch", message: CLOSE_WARNING, confirmText: "Trotzdem beenden", cancelText: "Weiterlaufen lassen", danger: true }).then((ok) => {
      if (ok) void backend.repairQuit();
    });
  });
}
