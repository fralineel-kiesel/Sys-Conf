// Modul „Checks“ (Etappe 3): Diagnose mit Ampel, Erklärung und „Was tun“ – die Prüfungen sind
// ausschliesslich lesend; auf Klick öffnet es höchstens die passende Stelle in Windows (feste
// Liste im Backend, checks/open.rs). Etappe 7: genau drei Reparaturen (views/checks/repair.ts),
// nur auf Klick mit Bestätigung, nie während einer Prüfung.
//
// Kopf: [Prüfung starten] bzw. [Erneut prüfen], Zeitpunkt der letzten Prüfung, Zusammenfassung.
// Karten: Hardware-Zustand · Windows & Treiber · Sicherheit · Windows-11-Bereitschaft, darunter
// der Kühlungs-Check (eigener Knopf, nie Teil von „Prüfung starten“).
// Pro Gruppe Auffälliges oben, Unauffälliges eingeklappt („7 in Ordnung“).
// Geprüft wird nur auf Klick – nie automatisch, nie im Hintergrund.
import { backend, errorText } from "../api";
import { checks } from "../checkstore";
import { checksSection, fmtRunTime, GROUPS, overallStatus, progressText, splitGroup, statusKind, summarize, summaryText, win11Parts } from "../checksutil";
import { nav } from "../nav";
import type { CheckGroup, Finding } from "../checktypes";
import { registerCommands } from "../registry";
import { registerReportSection } from "../reportregistry";
import { onStateChange, state } from "../state";
import { askRestartAsAdmin } from "../ui/admin";
import { h, replaceChildren } from "../ui/dom";
import { icon } from "../ui/icons";
import { status } from "../ui/statusbar";
import { linkButton, pageHead, panel, progress, statusDot, statusText, tbutton } from "../ui/widgets";
import { createCoolingCard } from "./checks/cooling";
import { findingRow } from "./checks/finding";
import { createRepairsCard, initRepairCloseWarning, openRepair } from "./checks/repair";

export interface ChecksModule {
  el: HTMLElement;
  activate(): void;
  deactivate(): void;
  /** „Prüfung starten“ (Button, F5, Palette) */
  start(): void;
}

const isWin11 = () => state.windows?.isWin11 ?? true;

/** Kurzer Zähler rechts im Kartenkopf: „1 Problem · 2 Hinweise“ bzw. „alles in Ordnung“. */
export function groupBadge(list: Finding[]): HTMLElement | null {
  if (!list.length) return null;
  const s = summarize(list, false);
  const parts: string[] = [];
  if (s.problem) parts.push(`${s.problem} ${s.problem === 1 ? "Problem" : "Probleme"}`);
  if (s.hint) parts.push(`${s.hint} ${s.hint === 1 ? "Hinweis" : "Hinweise"}`);
  if (s.unknown) parts.push(`${s.unknown} nicht prüfbar`);
  return statusText(statusKind(overallStatus(s)), parts.length ? parts.join(" · ") : "alles in Ordnung");
}

/** Inhalt einer Gruppe: Auffälliges + „nicht prüfbar“ oben, „in Ordnung“ eingeklappt. */
export function groupBody(list: Finding[]): HTMLElement {
  const { shown, collapsed } = splitGroup(list);
  const body = h("div", { class: "chk-list" }, ...shown.map((f) => findingRow(f)));
  if (collapsed.length) {
    let open = shown.length === 0 && collapsed.length <= 2;
    const toggle = h("button", { class: "disclosure chk-ok-toggle", type: "button", "aria-expanded": String(open) }, icon("triangle"), `${collapsed.length} in Ordnung`);
    const okList = h("div", { class: "chk-list chk-ok-list" }, ...collapsed.map((f) => findingRow(f)));
    okList.hidden = !open;
    toggle.addEventListener("click", () => {
      open = !open;
      toggle.setAttribute("aria-expanded", String(open));
      okList.hidden = !open;
    });
    body.append(h("div", { class: "chk-ok" }, toggle, okList));
  }
  return body;
}

/** Windows-11-Gruppe: Urteil + Kriterien. Unter Windows 11 eingeklappt und nur zur Information. */
export function win11Body(list: Finding[], win11: boolean): HTMLElement {
  const { verdict, criteria } = win11Parts(list);
  const crit = h("div", { class: "chk-list chk-criteria" }, ...criteria.map((f) => findingRow(f, { open: false })));
  if (!win11) return h("div", { class: "chk-list" }, verdict ? findingRow(verdict) : null, h("div", { class: "sub-head" }, "Anforderungen im Einzelnen"), crit);
  return h(
    "div",
    { class: "chk-list" },
    h("p", { class: "dim small" }, "Dieses Gerät läuft schon mit Windows 11. Zur Information: Erfüllt die Hardware die offiziellen Anforderungen? Zählt nicht in die Zusammenfassung."),
    verdict ? findingRow({ ...verdict, steps: [] }) : null,
    crit,
  );
}

export function createChecks(): ChecksModule {
  const cooling = createCoolingCard();
  const repairs = createRepairsCard();
  initRepairCloseWarning();
  let active = false;

  // --- Kopf -------------------------------------------------------------------------------
  const startBtn = tbutton("Prüfung starten", { primary: true, icon: "check", onclick: () => void start() });
  const sub = h("span", {}, "Noch nicht geprüft");
  const head = pageHead("check", "Checks", [sub], [startBtn], "green");

  // Zusammenfassung bzw. Fortschritt
  const summary = h("div", { class: "chk-summary" });
  const adminNote = h("div", { class: "chk-admin-note dim small" });

  const cards = {} as Record<CheckGroup, ReturnType<typeof panel>>;
  for (const g of GROUPS) cards[g.id] = panel(g.title, { cls: `chk-card chk-card-${g.id}` });
  // Windows 11: Kartentitel als Aufklapp-Dreieck (nur unter Windows 11 eingeklappt)
  let win11Open = false;
  const win11Toggle = h("button", { class: "disclosure", type: "button", "aria-expanded": "false" }, icon("triangle"), "HARDWARE-ANFORDERUNGEN VON WINDOWS 11");
  win11Toggle.addEventListener("click", () => {
    win11Open = !win11Open;
    render();
  });

  const intro = panel("NOCH NICHT GEPRÜFT", { cls: "chk-card chk-intro" });
  intro.body.append(
    h(
      "p",
      {},
      "„Prüfung starten“ prüft Hardware-Zustand, Windows & Treiber, Sicherheit und die Windows-11-Bereitschaft – meist in unter 30 Sekunden. " +
        "Sys-Conf verändert dabei nichts und geht nicht ins Internet.",
    ),
    h("p", { class: "dim small" }, "Den Kühlungs-Check (Volllast) startet man unten separat."),
  );

  const groupsHost = h("div", { class: "stack" });
  const el = h("section", { class: "view checks page-narrow", "data-view": "checks" }, head, summary, adminNote, h("div", { class: "stack chk-stack" }, groupsHost, cooling.el, repairs));

  // --- Darstellung ----------------------------------------------------------------------
  function render(): void {
    const p = checks.progress();
    const last = checks.last()?.checks ?? null;
    const running = !!p?.running;
    // Während des Laufs die neuen Befunde, sonst das gespeicherte bzw. abgebrochene Ergebnis
    const findings = running || p?.cancelled ? p!.findings : (last?.findings ?? null);
    const win11 = isWin11();

    startBtn.disabled = running;
    startBtn.replaceChildren(icon("check"), last || p ? "Erneut prüfen" : "Prüfung starten");
    sub.textContent = last ? `Zuletzt geprüft: ${fmtRunTime(last.at)}${last.durationSec ? ` (${last.durationSec} s)` : ""}` : "Noch nicht geprüft";

    // Zusammenfassung / Fortschritt
    if (running) {
      const cancel = tbutton("Abbrechen", { onclick: () => checks.cancel(), title: "Keine weiteren Prüfungen starten" });
      const now = p!.current.length ? `läuft: ${p!.current.join(", ")}` : "";
      replaceChildren(
        summary,
        h("div", { class: "chk-progress" }, progress(p!.total ? p!.done / p!.total : 0, { label: "Fortschritt", inline: true }), h("span", {}, p!.total ? progressText(p!.done, p!.total) : "wird vorbereitet …"), cancel),
        now ? h("div", { class: "dim small" }, now) : null,
      );
    } else if (findings) {
      const s = summarize(findings, win11);
      replaceChildren(
        summary,
        // Punkt in der Farbe des Gesamtzustands, Text neutral (sonst wirkt alles wie eine Fehlermeldung)
        h("div", { class: "chk-sum-line" }, statusDot(statusKind(overallStatus(s))), h("span", {}, summaryText(s))),
        p?.cancelled ? h("div", { class: "tag-warn small" }, "Abgebrochen – das Ergebnis ist unvollständig und wurde nicht gespeichert.") : null,
      );
    } else {
      replaceChildren(summary);
    }
    adminNote.hidden = state.isAdmin;
    replaceChildren(adminNote, "Ohne Adminrechte sind einzelne Prüfungen nur eingeschränkt möglich. ", linkButton("Als Administrator neu starten", () => void askRestartAsAdmin(undefined, "checks")));

    // Karten
    if (!findings) {
      replaceChildren(groupsHost, intro.el);
      return;
    }
    const els: HTMLElement[] = [];
    for (const g of GROUPS) {
      const list = findings.filter((f) => f.group === g.id);
      const c = cards[g.id];
      if (!list.length) {
        if (!running) continue; // trifft nicht zu (z. B. kein Akku) → nicht zeigen
        replaceChildren(c.right);
        replaceChildren(c.body, h("span", { class: "dim" }, "wird geprüft …"));
        if (g.id === "win11") c.title.replaceChildren(g.title);
        els.push(c.el);
        continue;
      }
      if (g.id === "win11") {
        const verdict = win11Parts(list).verdict;
        replaceChildren(c.right, verdict ? statusText(statusKind(verdict.status), verdict.value) : null);
        if (win11) {
          win11Toggle.setAttribute("aria-expanded", String(win11Open));
          c.title.replaceChildren(win11Toggle);
          c.body.hidden = !win11Open;
        } else {
          c.title.replaceChildren(g.title);
          c.body.hidden = false;
        }
        replaceChildren(c.body, win11Body(list, win11));
      } else {
        replaceChildren(c.right, groupBadge(list));
        replaceChildren(c.body, groupBody(list));
      }
      els.push(c.el);
    }
    replaceChildren(groupsHost, ...els);
  }

  async function start(): Promise<void> {
    if (checks.running()) return;
    // Nicht während des Kühlungs-Checks: die Volllast würde die Prüfungen ausbremsen und die Messung verfälschen
    if (cooling.running()) {
      status("Bitte warten, bis der Kühlungs-Check fertig ist (oder ihn abbrechen).");
      return;
    }
    status("Prüfung läuft …");
    try {
      const run = await checks.start();
      if (run) status(`Prüfung fertig: ${summaryText(summarize(run.findings, isWin11()))}`, "ok", "checks");
      else if (checks.progress()?.cancelled) status("Prüfung abgebrochen.", "info", "checks");
    } catch (e) {
      status(errorText(e), "error");
    }
  }

  checks.onChange(() => {
    if (active) render();
  });
  onStateChange(() => {
    if (active) render();
  });

  // --- Bericht: nimmt nur das gespeicherte Ergebnis, startet nie eine Prüfung ---------------
  registerReportSection({
    id: "checks",
    title: "Prüfungen",
    order: 45,
    defaultOn: true,
    build: async () => {
      const r = await checks.load();
      return checksSection(r.checks, r.cooling, isWin11());
    },
  });

  // --- Befehlspalette -------------------------------------------------------------------
  registerCommands([
    {
      id: "checks.start",
      title: "Prüfung starten",
      category: "TEST",
      hint: "F5 in Checks",
      keywords: "checks diagnose prüfen ampel erneut prüfung",
      run: () => {
        nav.show("checks");
        void start();
      },
    },
    ...(
      [
        ["temp", "Temp-Dateien löschen …", "aufräumen platz speicher temp temporär papierkorb reparatur"],
        ["firewall", "Windows-Firewall einschalten …", "firewall sicherheit reparatur"],
        ["sysfiles", "Systemdateien reparieren (DISM, SFC) …", "dism sfc scannow systemdateien reparatur absturz"],
      ] as const
    ).map(([id, title, keywords]) => ({
      id: `checks.repair.${id}`,
      title,
      category: "AKTION" as const,
      keywords,
      run: () => {
        nav.show("checks");
        openRepair(id);
      },
    })),
    {
      id: "checks.cooling",
      title: "Kühlungs-Check starten …",
      category: "TEST",
      keywords: "kühlung kuehlung lüfter volllast stress temperatur drosselung",
      run: () => {
        nav.show("checks");
        cooling.start();
      },
    },
  ]);

  return {
    el,
    activate() {
      if (active) return;
      active = true;
      render();
      void checks.load().then(() => {
        if (!active) return;
        render();
        if (backend.checksMockAutostart()) void start();
      });
      cooling.activate();
    },
    deactivate() {
      if (!active) return;
      active = false;
      cooling.deactivate();
    },
    start: () => void start(),
  };
}

