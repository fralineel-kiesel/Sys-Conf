// Modul „Einrichten“ (Etappe 5) – für frisch aufgesetzte Rechner.
//
// Aufbau (von oben): Kopf mit Hinweis „Nichts passiert, bis du auf Anwenden klickst.“ und [Protokoll] ·
// Preset-Leiste · Reiter Apps entfernen · Einstellungen · Programme · Updates · Leiste
// „Vorgemerkte Änderungen“ (bereichsübergreifend) mit [Verwerfen] und [Anwenden …].
//
// Regeln: Alles merkt NUR vor (auch Presets). Ausgeführt wird erst nach [Anwenden …] im Sheet –
// Einstellungen mit Snapshot und Rückgängig, Apps/Programme nur mit Häkchen (views/setup/sheet.ts).
// Nichts beim Öffnen, nichts im Hintergrund, kein Timer (ausser der Zeitanzeige einer laufenden Update-Suche).
import { backend, errorText } from "../api";
import { nav } from "../nav";
import { perf } from "../perfstore";
import { rowsOf } from "../perfutil";
import { registerCommands } from "../registry";
import { registerReportSection } from "../reportregistry";
import { setup } from "../setupstore";
import { ACCOUNT_SCOPE, CATEGORY_ORDER, HAND_INSTALL, CATEGORY_TITLE, otherAccountWarning, pendingSummary, splitPrograms, pendingTotal, presetSelection, PRIVACY_NOT_SET, SETUP_HINT, setupRequest, setupSection } from "../setuputil";
import type { LinkOpened, SetupState } from "../setuptypes";
import { askRestartAsAdmin } from "../ui/admin";
import { h, replaceChildren, type Child } from "../ui/dom";
import { icon } from "../ui/icons";
import { status } from "../ui/statusbar";
import { linkButton, noticeBox, pageHead, panel, tabs, tbutton } from "../ui/widgets";
import { pendingBar, settingRow } from "./power/parts";
import { openHistorySheet, openPlanSheet } from "./power/sheet";
import { restoreRequest } from "../perfutil";
import { appRow, handInstallCard, programRow, rebootNotice } from "./setup/parts";
import { confirmOverwrite, openLogSheet, openSaveSheet, presetBar } from "./setup/presets";
import { openSetupSheet } from "./setup/sheet";
import { createUpdates } from "./setup/updates";

export type SetupTab = "apps" | "settings" | "programs" | "updates";
const TAB_KEYS: Record<string, SetupTab> = { F1: "apps", F2: "settings", F3: "programs", F4: "updates" };

export interface SetupModule {
  el: HTMLElement;
  activate(): void;
  deactivate(): void;
  /** F5: Zustand neu lesen (ändert nichts) */
  refresh(): void;
  handleKey(key: string): void;
}

export function createSetup(): SetupModule {
  let active = false;
  let tab: SetupTab = "apps";
  let sheetOpen = false;
  let selectedPreset = "builtin:fresh";
  /** Gruppe „Browser“ aufgeklappt (Standard: ja) */
  let browsersOpen = true;
  const updates = createUpdates();

  // --- Kopf -------------------------------------------------------------------------------
  const logBtn = tbutton("Protokoll", { onclick: () => showLog(), title: "Was Sys-Conf im Modul Einrichten ausgeführt hat" });
  const undoBtn = tbutton("Verlauf (Rückgängig) …", { onclick: () => showHistory(), title: "Einstellungen zurück auf einen früheren Stand (mit Vorschau). Apps und Programme nicht." });
  const head = pageHead("window", "Einrichten", [SETUP_HINT], [undoBtn, logBtn], "blue");
  const notices = h("div", { class: "perf-notices" });
  const presetHost = h("div", { class: "setup-preset-host" });
  const tabBar = tabs<SetupTab>(
    [
      { value: "apps", label: "Apps entfernen", title: "F1" },
      { value: "settings", label: "Einstellungen", title: "F2" },
      { value: "programs", label: "Programme", title: "F3" },
      { value: "updates", label: "Updates", title: "F4" },
    ],
    tab,
    (t) => showTab(t),
  );
  // Nur der Inhalt scrollt (fill-body); Kopf, Preset-Leiste, Reiter und die Vorgemerkt-Leiste
  // bleiben stehen – so verdeckt die Leiste nie eine Zeile und ist ohne Scrollen sichtbar.
  const body = h("div", { class: "stack setup-body fill-body" });
  const lockNote = h("div", { class: "setup-lock-note" }, "Anwenden läuft – die Seite ist gesperrt, bis es fertig ist. Du kannst das Modul wechseln.");
  const barHost = h("div", { class: "perf-bar-host" });
  const el = h("section", { class: "view setup page-narrow view-fill", "data-view": "setup" }, head, notices, presetHost, tabBar.el, lockNote, body, barHost);

  const restartAdmin = () => void askRestartAsAdmin("Apps für alle Konten entfernen geht nur mit Administratorrechten.", "setup");
  const open = (id: string) => () => void backend.checksOpen(id).catch((e) => status(errorText(e), "error"));

  // --- Aktionen ------------------------------------------------------------------------------
  function showTab(t: SetupTab): void {
    tab = t;
    tabBar.set(t);
    if (t === "updates") updates.activate();
    else updates.deactivate();
    render();
  }

  function apply(): void {
    if (sheetOpen || setup.applying()) return;
    const st = perf.state();
    if (!pendingTotal(setup.pending(), st?.settings ?? [])) {
      status("Es ist nichts vorgemerkt.");
      return;
    }
    sheetOpen = true;
    openSetupSheet(
      setupRequest(setup.pending(), false),
      (applied) => {
        sheetOpen = false;
        if (applied) setup.discard();
        void setup.load(true);
      },
      (on) => setup.setApplying(on),
      vendorLinks(),
    );
  }

  /** Herstellerseite für Browser, die winget nicht installieren konnte */
  function vendorLinks() {
    if (!linkUrls) void loadLinks();
    return {
      linkFor: (id: string) => setup.state()?.programs.find((p) => p.id.toLowerCase() === id.toLowerCase())?.link ?? null,
      opener: { urls: linkUrls ?? new Map<string, string>(), onOpen: openLink },
    };
  }

  function showLog(): void {
    const s = setup.state();
    if (s) openLogSheet(s.log);
    else void setup.load(true).then((x) => x && openLogSheet(x.log));
  }

  function showHistory(): void {
    void perf.load(true).then((st) => {
      if (!st) return;
      openHistorySheet(st.history, (id) => openPlanSheet(restoreRequest(id), () => void setup.load(true)));
    });
  }

  async function pickPreset(file: string): Promise<void> {
    selectedPreset = file;
    try {
      const p = await backend.setupPresetLoad(file);
      const r = setup.mergePreset(p);
      status(`Preset „${p.name}“ vorgemerkt (${r.added} neu) – noch nichts geändert. Mit „Anwenden …“ siehst du zuerst alles.${r.notes.length ? ` ${r.notes.join(" ")}` : ""}`, "info", "setup");
    } catch (e) {
      status(errorText(e), "error");
    }
  }

  async function importPreset(): Promise<void> {
    try {
      const r = await backend.setupPresetImport();
      if (!r) return;
      selectedPreset = r.preset.file;
      await setup.load(true);
      status(`Preset „${r.preset.name}“ importiert${r.skipped ? ` – ${r.skipped} unbekannte ${r.skipped === 1 ? "Eintrag wird" : "Einträge werden"} übersprungen` : ""}. Noch nichts vorgemerkt.`, "ok");
    } catch (e) {
      status(errorText(e), "error");
    }
  }

  function savePreset(): void {
    openSaveSheet(async (name, description) => {
      const sel = presetSelection(setup.pending());
      const attempt = async (overwrite: boolean): Promise<string | null> => {
        try {
          const info = await backend.setupPresetSave(name, description, sel, overwrite);
          selectedPreset = info.file;
          await setup.load(true);
          status(`Preset „${info.name}“ gespeichert.`, "ok");
          return null;
        } catch (e) {
          const t = errorText(e);
          if (t.startsWith("EXISTS:")) return (await confirmOverwrite(t.slice(7))) ? attempt(true) : "Nicht gespeichert – anderen Namen wählen.";
          return t;
        }
      };
      return attempt(false);
    });
  }

  // --- Links (Von Hand installieren) ------------------------------------------------------------
  let linkUrls: Map<string, string> | null = null;
  async function loadLinks(): Promise<void> {
    linkUrls = new Map();
    try {
      for (const l of await backend.linksList()) linkUrls.set(l.id, l.url);
    } catch {
      /* ohne Adressen bleibt nur der Knopf */
    }
    if (active && tab === "programs") render();
  }
  async function openLink(id: string): Promise<LinkOpened | null> {
    try {
      const r = await backend.linkOpen(id);
      status(r.opened ? `Geöffnet: ${r.url}${r.elevated ? " (ohne Adminrechte, über den Explorer)" : ""}` : r.message, r.opened ? "ok" : "error", "setup");
      return r;
    } catch (e) {
      status(errorText(e), "error", "setup");
      return null;
    }
  }

  // --- Bereiche -------------------------------------------------------------------------------
  function appsBody(s: SetupState): Child[] {
    if (!s.apps.available) return [noticeBox({ title: "Auf diesem System nicht verfügbar", text: s.apps.reason || "Die Paketverwaltung von Windows antwortet nicht.", icon: "warning" })];
    const pending = setup.pending().apps;
    const card = panel("APPS ENTFERNEN", {
      right: [tbutton("Alle Empfehlungen ankreuzen", { small: true, onclick: () => setup.recommend(), title: "Nur unkritische Apps der Liste – merkt nur vor" })],
    });
    const rows: Child[] = [
      h("p", { class: "dim small" }, "Nur vorinstallierte Apps von einer festen Liste. Microsoft Store, App Installer (winget), Windows-Sicherheit, Terminal, Einstellungen, Edge und Systemteile sind nie auswählbar."),
    ];
    if (!s.apps.rows.length) rows.push(h("p", {}, "Keine App der Liste ist installiert – nichts zu tun."));
    for (const c of CATEGORY_ORDER) {
      const list = s.apps.rows.filter((r) => r.category === c);
      if (!list.length) continue;
      rows.push(h("div", { class: "report-label setup-cat" }, CATEGORY_TITLE[c]));
      // ab 900 px Containerbreite zwei Spalten je Gruppe (.lgrid)
      rows.push(h("div", { class: "lgrid" }, ...list.map((r) => appRow(r, pending.has(r.id), (on) => setup.setApp(r.id, on)))));
    }
    if (!s.admin) rows.push(h("div", { class: "dim small" }, "Ohne Adminrechte nur für dein Konto. ", linkButton("Als Administrator neu starten", restartAdmin), " – dann auch für alle Konten."));
    replaceChildren(card.body, ...rows);
    return [card.el];
  }

  function settingsBody(s: SetupState): Child[] {
    const st = perf.state();
    if (!st) return [h("div", { class: "dim" }, perf.error() ?? "Einstellungen werden gelesen …")];
    const pending = setup.pending().settings;
    const row = (g: "privacy" | "shell") => rowsOf(st.settings, g).map((r) => settingRow(r, { pending: pending.get(r.ids[0]), onChange: (v) => setup.setSetting(r.ids, v) }));
    const privacy = panel("DATENSCHUTZ", { right: [h("span", { class: "dim small" }, ACCOUNT_SCOPE)] });
    replaceChildren(
      privacy.body,
      ...row("privacy"),
      h(
        "div",
        { class: "perf-row perf-info-row" },
        h("div", { class: "perf-main" }, h("span", { class: "dim small" }, PRIVACY_NOT_SET)),
        h("div", { class: "perf-side" }, tbutton("Datenschutzeinstellungen öffnen", { small: true, onclick: open("privacy") })),
      ),
    );
    const shell = panel("EXPLORER, TASKLEISTE UND START", { right: [h("span", { class: "dim small" }, ACCOUNT_SCOPE)] });
    replaceChildren(shell.body, ...row("shell"), h("div", { class: "dim small setup-note" }, "Explorer-Einstellungen wirken im nächsten Explorer-Fenster, Taskleiste und Start eventuell erst nach erneuter Anmeldung. Sys-Conf startet den Explorer nie neu."));
    const kb = panel("TASTATUR");
    const k = s.keyboard;
    replaceChildren(
      kb.body,
      h(
        "div",
        { class: "perf-row perf-info-row" },
        h("div", { class: "perf-main" }, h("span", {}, "Aktuelles Tastaturlayout: ", h("strong", {}, [k.language, k.layout].filter(Boolean).join(" – ") || "nicht lesbar")), h("div", { class: "perf-help dim small" }, "Sys-Conf ändert das Layout nicht. Tastaturlayout und Datenschutzfragen im Windows-Setup gehören in die Antwortdatei (autounattend.xml).")),
        h("div", { class: "perf-side" }, tbutton("Spracheinstellungen öffnen", { small: true, onclick: open("language") })),
      ),
    );
    return [privacy.el, shell.el, kb.el, h("div", { class: "dim small" }, "Die Windows-Extras (Vorgeschlagene Inhalte, Spielmodus) stehen im Modul Leistung. ", linkButton("Zu Leistung", () => nav.show("power")))];
  }

  function programsBody(s: SetupState): Child[] {
    const out: Child[] = [];
    if (!s.winget.available)
      out.push(
        noticeBox({
          title: "winget nicht verfügbar",
          text: s.winget.reason,
          icon: "warning",
          actions: [tbutton("App Installer im Store öffnen", { onclick: open("appinstaller"), title: "Öffnet die Seite im Browser bzw. im Microsoft Store – Sys-Conf installiert nichts selbst" })],
        }),
      );
    const pending = setup.pending().programs;
    const isOn = (id: string) => [...pending.keys()].some((k) => k.toLowerCase() === id.toLowerCase());
    const state = s.winget.available ? "curated" : "unavailable";
    if (!linkUrls) void loadLinks();
    const opener = { urls: linkUrls ?? new Map<string, string>(), onOpen: openLink };
    const { browsers, others } = splitPrograms(s.programs);
    // Läuft Sys-Conf unter einem anderen Administratorkonto, landen Programme „nur dieses Konto“ dort
    if (s.admin && s.otherAccount) out.push(noticeBox({ title: "Anderes Konto", text: otherAccountWarning(s.accounts.user, s.accounts.sessionUser), icon: "warning" }));
    // Gruppe „Browser“ (Etappe 7): oben, zuklappbar, mit Herstellerseite als Ausweg
    if (browsers.length) {
      const pendingHere = browsers.filter((p) => isOn(p.id)).length;
      const disclosure = h("button", { class: "disclosure", type: "button", "aria-expanded": String(browsersOpen) }, icon("triangle"), "BROWSER");
      const bc = panel(disclosure, { cls: "setup-browsers", right: [h("span", { class: "dim small" }, pendingHere ? `${pendingHere} vorgemerkt` : `${browsers.length} Browser`)] });
      disclosure.addEventListener("click", () => {
        browsersOpen = !browsersOpen;
        render();
      });
      bc.body.hidden = !browsersOpen;
      replaceChildren(
        bc.body,
        h("p", { class: "dim small" }, "Über winget, wie alle Programme. Klappt es nicht, führt „Herstellerseite“ zur offiziellen Download-Seite (ohne Adminrechte geöffnet)."),
        h("div", { class: "lgrid" }, ...browsers.map((p) => programRow(p, isOn(p.id), (on) => setup.setProgram(p.id, on), state, opener))),
      );
      out.push(bc.el);
    }
    const card = panel("PROGRAMME (KURATIERTE LISTE)", { right: [h("span", { class: "dim small" }, s.winget.available ? `winget${s.winget.version ? ` · App Installer ${s.winget.version}` : ""}` : "winget fehlt")] });
    replaceChildren(
      card.body,
      h("p", { class: "dim small" }, "Installiert wird über winget aus der Quelle „winget“, direkt von den Herstellern. Kein Suchfeld, keine freie Suche – eigene Programme nur über ein Preset."),
      h("div", { class: "lgrid" }, ...others.map((p) => programRow(p, isOn(p.id), (on) => setup.setProgram(p.id, on), state))),
    );
    out.push(card.el);
    const custom = [...pending].filter(([id]) => !s.programs.some((p) => p.id.toLowerCase() === id.toLowerCase()));
    if (custom.length) {
      const pc = panel("AUS DEM PRESET");
      replaceChildren(
        pc.body,
        h("p", { class: "warn-text small" }, "Diese winget-IDs stammen aus einem Preset. Sys-Conf hat sie nicht geprüft – nur vormerken, wenn du der Quelle vertraust."),
        h("div", { class: "lgrid" }, ...custom.map(([id]) => programRow({ id, name: id, publisher: "", summary: "" }, true, (on) => setup.setProgram(id, on, true), "preset"))),
      );
      out.push(pc.el);
    }
    // Von Hand installieren: Sys-Conf öffnet nur die Seite (Regel 21), installiert nichts
    out.push(handInstallCard(HAND_INSTALL, { elevated: s.admin, urls: linkUrls ?? new Map(), onOpen: openLink }));
    return out;
  }

  // --- Darstellung ----------------------------------------------------------------------
  function render(): void {
    const s = setup.state();
    const err = setup.error();
    const locked = setup.applying();
    el.classList.toggle("setup-locked", locked);
    lockNote.hidden = !locked;
    logBtn.disabled = !s;
    if (!s) {
      replaceChildren(notices, err ? noticeBox({ title: "Zustand nicht lesbar", text: err, actions: [tbutton("Erneut lesen", { onclick: () => void setup.load(true) })] }) : null);
      replaceChildren(presetHost);
      replaceChildren(body, err ? null : h("div", { class: "dim" }, "Wird gelesen …"));
      replaceChildren(barHost);
      return;
    }
    updates.setRebootPending(s.rebootPending);
    replaceChildren(notices, s.rebootPending && tab !== "updates" ? rebootNotice() : null, s.log.notice ? h("p", { class: "warn-text small" }, s.log.notice) : null);
    const n = pendingTotal(setup.pending(), perf.state()?.settings ?? []);
    replaceChildren(presetHost, presetBar(s.presets, selectedPreset, { onPick: (f) => void pickPreset(f), onImport: () => void importPreset(), onSave: savePreset, canSave: n > 0, disabled: locked }));
    if (tab === "updates") replaceChildren(body, updates.el);
    else replaceChildren(body, ...(tab === "apps" ? appsBody(s) : tab === "settings" ? settingsBody(s) : programsBody(s)));
    replaceChildren(barHost, n && !locked ? pendingBar(pendingSummary(n), () => setup.discard(), apply) : null);
  }

  setup.onChange(() => {
    if (active) render();
  });
  perf.onChange(() => {
    if (active && tab === "settings") render();
  });

  // --- Bericht: liest nur, ändert nie etwas ---------------------------------------------------
  registerReportSection({
    id: "setup",
    title: "Einrichtung",
    order: 55,
    defaultOn: true,
    build: async () => {
      const s = await setup.load(true);
      return setupSection(s, perf.state()?.settings ?? null, s?.log ?? null);
    },
  });

  // --- Befehlspalette: öffnen und vormerken – nie anwenden -------------------------------------
  const go = (t: SetupTab) => {
    nav.show("setup");
    showTab(t);
  };
  registerCommands([
    { id: "setup.open", title: "Einrichten", category: "SEITE", keywords: "einrichten windows einrichten debloat neu aufsetzen", run: () => nav.show("setup") },
    { id: "setup.apps", title: "Apps entfernen", category: "SEITE", hint: "F1", keywords: "einrichten apps entfernen debloat vorinstalliert", run: () => go("apps") },
    { id: "setup.settings", title: "Einrichten: Einstellungen", category: "SEITE", hint: "F2", keywords: "einrichten datenschutz explorer dateiendungen taskleiste", run: () => go("settings") },
    { id: "setup.programs", title: "Programme", category: "SEITE", hint: "F3", keywords: "einrichten programme winget installieren software", run: () => go("programs") },
    { id: "setup.updates", title: "Updates", category: "SEITE", hint: "F4", keywords: "einrichten windows update updates suchen", run: () => go("updates") },
    {
      id: "setup.preset",
      title: "Preset vormerken …",
      category: "AKTION",
      hint: "wendet nicht an",
      keywords: "einrichten preset vorlage vormerken",
      run: () => {
        nav.show("setup");
        void setup.load().then(() => requestAnimationFrame(() => (presetHost.querySelector("select") as HTMLSelectElement | null)?.focus()));
      },
    },
    {
      id: "setup.preset.builtin",
      title: "Preset „Frischer Laptop (Vorschlag)“ vormerken",
      category: "AKTION",
      hint: "wendet nicht an",
      keywords: "einrichten preset frischer laptop vorschlag",
      run: () => {
        nav.show("setup");
        void setup.load().then(() => pickPreset("builtin:fresh"));
      },
    },
    { id: "setup.log", title: "Einrichten: Protokoll", category: "AKTION", keywords: "einrichten protokoll log", run: () => (nav.show("setup"), showLog()) },
  ]);

  return {
    el,
    activate() {
      if (active) return;
      active = true;
      render();
      if (tab === "updates") updates.activate();
      // Beim Öffnen nur LESEN – nie etwas ändern
      void setup.load(true);
    },
    deactivate() {
      active = false;
      updates.deactivate();
    },
    refresh() {
      void setup.load(true).then((s) => status(s ? "Einrichten neu gelesen" : "Neu lesen fehlgeschlagen", s ? "info" : "error"));
    },
    handleKey(key: string) {
      const t = TAB_KEYS[key];
      if (t) showTab(t);
    },
  };
}
