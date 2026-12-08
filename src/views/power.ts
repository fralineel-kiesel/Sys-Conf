// Modul „Leistung“ (Etappe 4) – das erste Modul, das etwas verändert.
//
// Aufbau (von oben): Kopf mit [Verlauf] und ggf. „Rückgängig: …“ · Hinweise (Abweichung, Verlauf) ·
// Modus-Auswahl (Sparsam · Ausgewogen · Leistung) · Karten Energie, Visuelle Effekte,
// Autostart-Programme, Windows-Extras · Leiste „Vorgemerkte Änderungen“.
//
// Regeln: Modi und Einzelschalter merken NUR vor. Geschrieben wird erst nach [Anwenden …] im
// Sheet – mit Snapshot vorher, Zurücklesen nachher und Rückgängig (views/power/sheet.ts).
// Nichts beim Öffnen, nichts im Hintergrund, kein Timer.
import { backend, errorText } from "../api";
import { nav } from "../nav";
import {
  BG_APPS_WIN10,
  BG_APPS_WIN11,
  GROUP_TITLE,
  MODE_LABEL,
  MODE_ONLY_BALANCED,
  NO_HIBERNATE,
  NO_POWER_MODE,
  PERF_HINT,
  pendingCount,
  pendingText,
  perfSection,
  restoreRequest,
  rowsOf,
  undoLabel,
  VISUAL_SCOPE,
} from "../perfutil";
import { perf } from "../perfstore";
import type { ModeId, PerfGroup, PerfState } from "../perftypes";
import { registerCommands } from "../registry";
import { registerReportSection } from "../reportregistry";
import { askRestartAsAdmin } from "../ui/admin";
import { h, replaceChildren } from "../ui/dom";
import { status } from "../ui/statusbar";
import { linkButton, noticeBox, pageHead, panel, tbutton } from "../ui/widgets";
import { driftNotice, modeBody, pendingBar, settingRow } from "./power/parts";
import { openHistorySheet, openPlanSheet } from "./power/sheet";
import { startupBody } from "./power/startup";

export interface PowerModule {
  el: HTMLElement;
  activate(): void;
  deactivate(): void;
  /** F5: Zustand neu lesen (ändert nichts) */
  refresh(): void;
}

export function createPower(): PowerModule {
  let active = false;
  let sheetOpen = false;

  // --- Kopf -------------------------------------------------------------------------------
  const undoBtn = tbutton("Rückgängig", { icon: "back", onclick: () => undoLast(), title: "Zustand vor der letzten Änderung wiederherstellen (mit Vorschau)" });
  const historyBtn = tbutton("Verlauf", { onclick: () => showHistory(), title: "Die letzten Änderungen durch Sys-Conf" });
  const head = pageHead("gauge", "Leistung", [PERF_HINT], [undoBtn, historyBtn], "orange");

  const notices = h("div", { class: "perf-notices" });
  const adminNote = h("div", { class: "chk-admin-note dim small" });
  const modeCard = panel("MODUS", { cls: "perf-card perf-mode-card" });
  const cards: Record<"power" | "visual" | "startup" | "extras", ReturnType<typeof panel>> = {
    power: panel(GROUP_TITLE.power, { cls: "perf-card" }),
    visual: panel(GROUP_TITLE.visual, { cls: "perf-card" }),
    startup: panel(GROUP_TITLE.startup, { cls: "perf-card perf-card-wide" }),
    extras: panel(GROUP_TITLE.extras, { cls: "perf-card" }),
  };
  const loadingLine = h("div", { class: "dim" }, "Einstellungen werden gelesen …");
  // Wie Einrichten: nur der Inhalt scrollt, die Vorgemerkt-Leiste bleibt sichtbar und verdeckt nichts
  const body = h("div", { class: "stack perf-stack fill-body" });
  const barHost = h("div", { class: "perf-bar-host" });
  const el = h("section", { class: "view power page-narrow view-fill", "data-view": "power" }, head, notices, adminNote, body, barHost);

  // --- Aktionen ------------------------------------------------------------------------------
  const restartAdmin = () => void askRestartAsAdmin("Einige Einstellungen gelten für den ganzen PC und brauchen Administratorrechte.", "power");

  function openSheet(req: Parameters<typeof openPlanSheet>[0]): void {
    if (sheetOpen) return;
    sheetOpen = true;
    openPlanSheet(req, (applied) => {
      sheetOpen = false;
      if (applied) perf.discard();
      void perf.load(true);
    });
  }

  function applyPending(): void {
    if (!perf.pending().size) {
      status("Es ist nichts vorgemerkt.");
      return;
    }
    openSheet(perf.request());
  }

  function undoLast(): void {
    const last = perf.state()?.history.entries[0];
    if (last) openSheet(restoreRequest(last.id));
  }

  function showHistory(): void {
    const st = perf.state();
    if (!st) return;
    openHistorySheet(st.history, (id) => openSheet(restoreRequest(id)));
  }

  function pickMode(m: ModeId): void {
    perf.pickMode(m);
    status(`Modus „${MODE_LABEL[m]}“ vorgemerkt – noch nichts geändert. Mit „Anwenden …“ siehst du zuerst, was sich ändert.`, "info", "power");
  }

  // --- Darstellung ----------------------------------------------------------------------
  function renderCards(st: PerfState): HTMLElement[] {
    const pending = perf.pending();
    const rowEls = (group: PerfGroup) =>
      rowsOf(st.settings, group).map((r) =>
        settingRow(r, {
          pending: pending.get(r.ids[0]),
          onChange: (v) => perf.set(r.ids, v),
        }),
      );

    // Energie
    const power = cards.power;
    const pRows = rowsOf(st.settings, "power").filter((r) => !(r.kind === "mode" && r.avail === "missing"));
    replaceChildren(
      power.body,
      !st.caps.powerMode ? h("div", { class: "dim small" }, NO_POWER_MODE) : null,
      st.caps.powerMode && !st.caps.balancedActive ? h("div", { class: "warn-text small" }, MODE_ONLY_BALANCED) : null,
      ...pRows.map((r) => settingRow(r, { pending: pending.get(r.ids[0]), onChange: (v) => perf.set(r.ids, v) })),
      st.caps.hibernate === false ? h("div", { class: "dim small" }, NO_HIBERNATE) : null,
    );

    // Visuelle Effekte
    replaceChildren(cards.visual.right, h("span", { class: "dim small" }, VISUAL_SCOPE));
    replaceChildren(cards.visual.body, ...rowEls("visual"));

    // Autostart
    replaceChildren(
      cards.startup.body,
      startupBody(st.startup, st.settings, st.startupNotes, {
        pending,
        admin: st.caps.admin,
        onToggle: (id, on) => perf.set([id], { k: "bool", v: on }),
        onTaskmgr: () => void backend.checksOpen("taskmgr").catch((e) => status(errorText(e), "error")),
        onRestartAdmin: restartAdmin,
      }),
    );

    // Windows-Extras
    const bgTarget = st.caps.win11 ? "appsfeatures" : "backgroundapps";
    replaceChildren(
      cards.extras.body,
      ...rowEls("extras"),
      h(
        "div",
        { class: "perf-row perf-info-row" },
        h("div", { class: "perf-main" }, h("span", { class: "dim small" }, st.caps.win11 ? BG_APPS_WIN11 : BG_APPS_WIN10)),
        h("div", { class: "perf-side" }, tbutton("Einstellungen öffnen", { small: true, onclick: () => void backend.checksOpen(bgTarget).catch((e) => status(errorText(e), "error")) })),
      ),
    );
    return [cards.power.el, cards.visual.el, cards.startup.el, cards.extras.el];
  }

  function render(): void {
    const st = perf.state();
    const err = perf.error();
    const label = st ? undoLabel(st.history) : null;
    undoBtn.hidden = !label;
    undoBtn.title = label ? `${label} (mit Vorschau)` : "";
    undoBtn.replaceChildren(label ?? "Rückgängig");
    historyBtn.disabled = !st;

    if (!st) {
      replaceChildren(notices, err ? noticeBox({ title: "Einstellungen nicht lesbar", text: err, actions: [tbutton("Erneut lesen", { onclick: () => void perf.load(true) })] }) : null);
      replaceChildren(body, err ? null : loadingLine);
      replaceChildren(barHost);
      adminNote.hidden = true;
      return;
    }
    replaceChildren(
      notices,
      st.history.notice ? noticeBox({ title: "Achtung", text: st.history.notice }) : null,
      st.drift.length ? driftNotice(st.drift) : null,
    );
    adminNote.hidden = st.caps.admin;
    replaceChildren(adminNote, "Ohne Adminrechte sind einzelne Einstellungen gesperrt (Schnellstart, Autostart für alle Benutzer). ", linkButton("Als Administrator neu starten", restartAdmin));

    replaceChildren(modeCard.body, modeBody(st.modes, st.currentMode, perf.pendingMode(), pickMode));
    replaceChildren(body, modeCard.el, ...renderCards(st));

    const n = pendingCount(perf.pending(), st.settings);
    replaceChildren(barHost, n ? pendingBar(pendingText(n), () => perf.discard(), applyPending) : null);
  }

  perf.onChange(() => {
    if (active) render();
  });

  // --- Bericht: liest nur, ändert nie etwas ---------------------------------------------------
  registerReportSection({
    id: "perf",
    title: "Leistung & Einstellungen",
    order: 50,
    defaultOn: true,
    build: async () => perfSection(await perf.load(true)),
  });

  // --- Befehlspalette: Modi merken nur vor und öffnen die Karte – sie wenden nie an ------------
  const showAndPick = (m: ModeId) => {
    nav.show("power");
    void perf.load().then(() => {
      pickMode(m);
      requestAnimationFrame(() => modeCard.el.scrollIntoView({ block: "nearest" }));
    });
  };
  registerCommands([
    { id: "power.open", title: "Leistung", category: "SEITE", keywords: "leistung energie modus effekte performance", run: () => nav.show("power") },
    { id: "power.mode.saver", title: "Modus Sparsam vormerken", category: "AKTION", hint: "wendet nicht an", keywords: "leistung modus sparsam akku energie", run: () => showAndPick("saver") },
    { id: "power.mode.balanced", title: "Modus Ausgewogen vormerken", category: "AKTION", hint: "wendet nicht an", keywords: "leistung modus ausgewogen standard", run: () => showAndPick("balanced") },
    { id: "power.mode.performance", title: "Modus Leistung vormerken", category: "AKTION", hint: "wendet nicht an", keywords: "leistung modus performance schnell", run: () => showAndPick("performance") },
    {
      id: "power.autostart",
      title: "Autostart-Programme",
      category: "SEITE",
      keywords: "autostart start anmelden programme",
      run: () => {
        nav.show("power");
        requestAnimationFrame(() => cards.startup.el.scrollIntoView({ block: "start" }));
      },
    },
    { id: "power.history", title: "Leistung: Verlauf / Rückgängig", category: "AKTION", keywords: "rückgängig verlauf snapshot wiederherstellen", run: () => {
      nav.show("power");
      void perf.load().then(() => showHistory());
    } },
  ]);

  return {
    el,
    activate() {
      if (active) return;
      active = true;
      render();
      // Beim Öffnen nur LESEN (Ist-Zustand, Verlauf, Abweichungen) – nie etwas ändern
      void perf.load(true);
    },
    deactivate() {
      active = false;
    },
    refresh() {
      void perf.load(true).then((s) => status(s ? "Leistung neu gelesen" : "Neu lesen fehlgeschlagen", s ? "info" : "error"));
    },
  };
}
