// Einstiegspunkt: baut das Fenster auf (Chrome, Seitenleiste, Inhalt, Konsole,
// Statusleiste) und verbindet Navigation, Tastenkürzel und Kompaktmodus.
import "./styles.css";
import { backend, errorText, initBackend, isTauri } from "./api";
import { loadConfig } from "./config";
import { events } from "./events";
import { MODULES, SETTINGS_MODULE, type ModuleDef } from "./modules";
import { nav } from "./nav";
import { registerCommand, registerCommands } from "./registry";
import { applySettings, FONT_DEFAULT, isNetSection, setFontSize, settings, type ModuleId, type NetSection, type ViewId } from "./settings";
import { onStateChange, refreshAll, state } from "./state";
import { askRestartAsAdmin } from "./ui/admin";
import { createChrome } from "./ui/chrome";
import { createConsole } from "./ui/console";
import { h, prefs } from "./ui/dom";
import { icon } from "./ui/icons";
import { dialogOpen } from "./ui/modal";
import { openPalette, paletteOpen, togglePalette } from "./ui/palette";
import { createStatusbar, status, statusModuleChanged } from "./ui/statusbar";
import { APP_OWNER } from "./statusmsg";
import { openReportDialog } from "./ui/reportdialog";
import { initUpdates } from "./ui/updates";
import { createCompact } from "./views/compact";
import { compactKindFor, hasCompactButton } from "./compactutil";
import { temps } from "./tempstore";
import { createGallery } from "./views/gallery";
import { createInfos } from "./views/infos";
import { createTemps } from "./views/temps";
import { createChecks } from "./views/checks";
import { createPower } from "./views/power";
import { createSetup } from "./views/setup";
import { createNet } from "./views/net";
import { createOverview } from "./views/overview";
import { refreshPawnio } from "./views/pawnio";
import { createSettings } from "./views/settings";

const params = new URLSearchParams(location.search);

function main(): void {
  applySettings(); // Schriftgrösse usw. vor dem ersten Zeichnen setzen
  const app = document.getElementById("app")!;

  // --- Module ----------------------------------------------------------------------
  let currentModule: ModuleId | null = null;
  // Verlauf: Ein „Ort“ ist ein Modul oder – im Netz-Modul – der Netz-Bereich.
  // (Vor createNet anlegen: das Netz-Modul meldet seinen Bereich schon beim Erzeugen.)
  const past: ViewId[] = [];
  let future: ViewId[] = [];
  let lastLoc: ViewId | null = null;
  let travelling = false;
  let netRef: ReturnType<typeof createNet> | null = null;
  const currentLocation = (): ViewId | null => (currentModule === "net" && netRef ? netRef.current() : currentModule);
  const net = createNet(() => noteLocation());
  netRef = net;
  const infos = createInfos();
  const tempsView = createTemps();
  const checksView = createChecks();
  const powerView = createPower();
  const setupView = createSetup();
  const overview = createOverview(() => void openReportDialog());
  const views: Record<ModuleId, HTMLElement> = {
    overview: overview.el,
    infos: infos.el,
    temps: tempsView.el,
    net: net.el,
    checks: checksView.el,
    power: powerView.el,
    setup: setupView.el,
    settings: createSettings(),
  };
  // Module mit Timern: nur aktiv, solange sichtbar (das Netz-Modul reicht es an seine Bereiche weiter)
  // (Infos hat keine Timer – activate() lädt nur beim ersten Öffnen die Daten des Reiters)
  // Übersicht: lädt die Daten ihrer Karten erst, wenn sie sichtbar wird
  // Temps: misst nur, solange sichtbar (zusätzlich hält die Seite bei verdecktem Fenster selbst an)
  // Checks: der Kühlungs-Check stoppt sofort, wenn die Seite nicht mehr sichtbar ist
  // Einstellungen: Zustand von PawnIO erst beim Öffnen abfragen (nicht beim Start)
  const settingsLife = { activate: () => void refreshPawnio(), deactivate: () => {} };
  // Leistung: liest beim Öffnen nur den Ist-Zustand (kein Timer, nichts im Hintergrund)
  const lifecycle: Partial<Record<ModuleId, { activate(): void; deactivate(): void }>> = { net, infos, overview, temps: tempsView, checks: checksView, power: powerView, setup: setupView, settings: settingsLife };

  /** „Aktualisieren“ (Toolbar, F5): im Modul Infos den offenen Reiter neu lesen, sonst Adapter usw. */
  async function reload(): Promise<void> {
    if (currentModule === "infos") {
      infos.refresh();
      return;
    }
    if (currentModule === "temps") {
      tempsView.refresh();
      return;
    }
    // Checks: F5 = „Prüfung starten“ (ausdrücklicher Tastendruck, nie automatisch)
    if (currentModule === "checks") {
      checksView.start();
      return;
    }
    // Leistung: F5 liest den Zustand neu (ändert nie etwas)
    if (currentModule === "power") {
      powerView.refresh();
      return;
    }
    // Einrichten: F5 liest den Zustand neu (ändert nie etwas)
    if (currentModule === "setup") {
      setupView.refresh();
      return;
    }
    if (currentModule === "overview") overview.refresh();
    await refreshAll();
    status(state.error ? "Neu laden fehlgeschlagen" : "neu geladen", state.error ? "error" : "info");
  }
  // Galerie aller Bausteine (nur im Mock-Modus: ?gallery=1)
  const gallery = !isTauri && params.get("gallery") === "1" ? createGallery() : null;
  let galleryOn = false;

  let compactOn = false;
  const compact = createCompact({
    exit: () => void setCompact(false),
    // Umschalter im kleinen Fenster: nur die Fenstergrösse ändert sich
    kindChanged: (k) => void backend.setCompact(true, k).catch((e) => status(errorText(e), "error")),
    openTemps: () => show("temps"),
  });
  const mainEl = h("main", { class: "main" }, ...Object.values(views), gallery, compact.el);

  // --- Verlauf (Zurück/Vorwärts) ----------------------------------------------------
  function noteLocation(): void {
    const loc = currentLocation();
    if (!loc || loc === lastLoc) return;
    if (lastLoc && !travelling) {
      past.push(lastLoc);
      if (past.length > 50) past.shift();
      future = [];
    }
    lastLoc = loc;
    chrome.setNav(past.length > 0, future.length > 0);
  }
  const back = () => {
    const to = past.pop();
    if (!to || !lastLoc) return;
    future.push(lastLoc);
    travel(to);
  };
  const forward = () => {
    const to = future.pop();
    if (!to || !lastLoc) return;
    past.push(lastLoc);
    travel(to);
  };
  const travel = (to: ViewId) => {
    travelling = true;
    show(to);
    travelling = false;
    chrome.setNav(past.length > 0, future.length > 0);
  };

  // --- Kompaktmodus: Backend schaltet das Fenster, hier nur das Layout ----------------
  const setCompactUi = (on: boolean) => {
    if (on === compactOn) return;
    compactOn = on;
    document.body.classList.toggle("compact", on);
    // Im Browser (Mock) lässt sich das Fenster nicht verkleinern – Kasten in Zielgrösse zeigen
    if (!isTauri) document.body.classList.toggle("compact-sim", on);
    chrome.setCompact(on);
    chrome.setCompactVisible(on || hasCompactButton(currentModule));
    // Timer der verdeckten Seite pausieren bzw. wieder starten. Temps ↔ Kompakt „Temps“:
    // Verlauf übergeben (tempstore.handover), damit er nicht neu beginnt.
    if (on) {
      const kind = compactKindFor(currentModule);
      if (kind === "temps" && currentModule === "temps") temps.handover();
      if (currentModule) lifecycle[currentModule]?.deactivate();
      compact.setKind(kind);
      compact.activate();
    } else {
      if (compact.kind() === "temps" && currentModule === "temps") temps.handover();
      compact.deactivate();
      if (currentModule) lifecycle[currentModule]?.activate();
    }
  };
  /** Knopf, Palette: Ansicht passend zum offenen Modul (Temps → Temperaturen, sonst Netz). */
  const setCompact = (on: boolean) =>
    backend
      .setCompact(on, compactKindFor(currentModule))
      .then(setCompactUi)
      .catch((e) => status(errorText(e), "error"));
  events.compact.on((on) => {
    // Tray-Menü: das Backend kennt das Modul nicht – Grösse für Temps hier nachziehen
    if (on && !compactOn && compactKindFor(currentModule) !== "net") void backend.setCompact(true, compactKindFor(currentModule)).catch(() => {});
    setCompactUi(on);
  });

  // --- Navigation ----------------------------------------------------------------------
  const navItems = new Map<ModuleId, HTMLButtonElement>();

  /** Modul zeigen – oder direkt einen Netz-Bereich (z. B. nav.show("tests")). */
  function show(id: ViewId): void {
    const module: ModuleId = isNetSection(id) ? "net" : id;
    // Im Kompaktmodus heisst „Seite zeigen“: zurück zur normalen Ansicht.
    // Die Timer startet dann setCompactUi(false) für die neue Seite.
    const leavingCompact = compactOn;
    if (galleryOn && gallery) {
      galleryOn = false;
      gallery.hidden = true;
    }
    if (currentModule !== module && !leavingCompact) {
      if (currentModule) lifecycle[currentModule]?.deactivate();
      lifecycle[module]?.activate();
    }
    // Meldungen gehören zu ihrem Modul: beim Wechsel verschwinden sie (Etappe 6, statusmsg.ts)
    if (currentModule !== module) statusModuleChanged(module);
    currentModule = module;
    if (isNetSection(id)) net.show(id as NetSection);
    if (leavingCompact) void setCompact(false);
    for (const [key, el] of Object.entries(views)) el.hidden = key !== module;
    for (const [key, btn] of navItems) {
      const active = key === module;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-current", active ? "page" : "false");
    }
    // Konsole nur im Netz-Modul (dort laufen Befehle mit Ausgabe)
    app.classList.toggle("with-console", module === "net");
    // „Kompakt“ gibt es für Netz und Temps (Etappe 7) – der Knopf steht nur dort
    chrome.setCompactVisible(hasCompactButton(module) || compactOn);
    prefs.set("view", module);
    mainEl.scrollTop = 0;
    noteLocation();
  }
  nav.show = show;
  nav.current = () => currentModule;
  nav.startChecks = () => {
    show("checks");
    checksView.start();
  };
  nav.showInfo = (tab) => {
    show("infos");
    infos.show(tab);
  };

  // --- Fenster-Chrome ----------------------------------------------------------------------
  const chrome = createChrome({
    back,
    forward,
    refresh: () => void reload(),
    report: () => {
      if (!dialogOpen() && !paletteOpen()) void openReportDialog();
    },
    restartAsAdmin: () => void askRestartAsAdmin(),
    toggleCompact: () => void setCompact(!compactOn),
    openPalette: (text) => {
      if (!dialogOpen() && !paletteOpen()) openPalette(text);
    },
  });
  chrome.setNav(false, false);
  onStateChange(() => {
    chrome.setAdmin(state.isAdmin);
    chrome.setRefreshing(state.loading);
  });

  // --- Seitenleiste (Quellliste) ------------------------------------------------------------
  const sideItem = (m: ModuleDef, key: string | null, cls = "") => {
    const btn = h(
      "button",
      { class: `si ${cls}`, type: "button", onclick: () => show(m.id), title: key ? `${m.label} (${key})` : m.label },
      icon(m.icon, m.color),
      h("span", { class: "si-label" }, m.label),
    );
    navItems.set(m.id, btn);
    return btn;
  };
  const sidebar = h("nav", { class: "sidebar", "aria-label": "Module" });
  let group: string | null = null;
  MODULES.forEach((m, i) => {
    if (m.group !== group) {
      group = m.group;
      sidebar.append(h("div", { class: "sb-head" }, m.group));
    }
    sidebar.append(sideItem(m, `Strg+${i + 1}`));
  });
  sidebar.append(sideItem(SETTINGS_MODULE, "Strg+,", "si-settings"));

  // --- Befehlspalette: Module, Kompaktmodus, Neu laden ---------------------------------------
  registerCommands(
    MODULES.map((m, i) => ({
      id: `page.${m.id}`,
      title: `Gehe zu ${m.label}`,
      category: "SEITE" as const,
      hint: `Strg+${i + 1}`,
      keywords: m.summary,
      run: () => show(m.id),
    })),
  );
  registerCommand({
    id: "page.settings",
    title: "Gehe zu Einstellungen",
    category: "SEITE",
    hint: "Strg+,",
    keywords: "optionen schrift fenster tray autostart daten ordner updates",
    run: () => show("settings"),
  });
  registerCommands([
    {
      id: "app.compact.on",
      title: "Kompaktmodus einschalten",
      category: "EINSTELLUNG",
      hint: "im Modul Temps: Temperaturen, sonst Netz",
      keywords: "klein fenster vordergrund mini temperatur ping",
      visible: () => !compactOn,
      run: () => setCompact(true),
    },
    {
      id: "app.compact.off",
      title: "Kompaktmodus beenden",
      category: "EINSTELLUNG",
      keywords: "normal gross fenster",
      visible: () => compactOn,
      run: () => setCompact(false),
    },
  ]);
  registerCommand({
    id: "app.report",
    title: "Bericht exportieren …",
    category: "AKTION",
    keywords: "export html text speichern drucken ticket zwischenablage",
    run: () => openReportDialog(),
  });
  registerCommand({
    id: "app.reload",
    title: "Neu laden",
    category: "AKTION",
    hint: "F5",
    keywords: "aktualisieren refresh adapter",
    run: () => reload(),
  });

  app.append(chrome.el, sidebar, mainEl, createConsole(), createStatusbar());

  // Start-Ansicht: aus den Einstellungen oder das zuletzt verwendete Modul
  const savedView = (settings.startView === "last" ? prefs.get("view", "overview") : settings.startView) as ModuleId;
  show(savedView in views ? savedView : "overview");
  // Nach „Als Administrator neu starten“: dort weitermachen, wo man war (--view=…, feste Liste im Backend)
  if (!gallery) {
    void backend
      .getStartView()
      .then((v) => {
        if (v && v in views) show(v as ModuleId);
      })
      .catch(() => {});
  }
  if (gallery) {
    galleryOn = true;
    // Galerie statt Modul zeigen (Seitenleiste bleibt bedienbar)
    for (const el of Object.values(views)) el.hidden = true;
    for (const btn of navItems.values()) btn.classList.remove("active");
    lifecycle[currentModule!]?.deactivate();
    currentModule = null;
    gallery.hidden = false;
    app.classList.remove("with-console");
  }

  // --- Tastenkürzel ------------------------------------------------------------------------
  // Strg+K Befehlspalette · Strg+1…7 Module · Strg+, Einstellungen · F5 neu laden ·
  // Alt+←/→ Verlauf · F1–F9 gehören dem offenen Modul (Netz-Bereiche wie in Net-Conf,
  // Infos: F1 System · F2 Hardware · F3 Laufwerke · F4 Akku · F6 Software).
  // preventDefault bei F1–F10, damit WebView2 nicht Hilfe (F1), Suche (F3), Neu laden (F5)
  // oder Caret-Browsing (F7) auslöst.
  document.addEventListener(
    "keydown",
    (e) => {
      const blocked = dialogOpen() || paletteOpen();
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (!dialogOpen()) togglePalette();
        return;
      }
      if (e.ctrlKey && !e.altKey && /^[1-7]$/.test(e.key)) {
        e.preventDefault();
        if (!blocked) show(MODULES[Number(e.key) - 1].id);
        return;
      }
      if (e.ctrlKey && !e.altKey && e.key === ",") {
        e.preventDefault();
        if (!blocked) show("settings");
        return;
      }
      if (e.altKey && !e.ctrlKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
        e.preventDefault();
        if (!blocked) (e.key === "ArrowLeft" ? back : forward)();
        return;
      }
      if (!/^F([1-9]|10)$/.test(e.key)) return;
      e.preventDefault();
      if (blocked) return;
      if (e.key === "F5") void reload();
      else if (currentModule === "net" && !compactOn) net.handleKey(e.key);
      else if (currentModule === "infos" && !compactOn) infos.handleKey(e.key);
      else if (currentModule === "setup" && !compactOn) setupView.handleKey(e.key);
    },
    true,
  );

  // Schriftgrösse: Strg + / Strg − / Strg 0 (über die App-Einstellung –
  // das Zoomen des WebViews wird verhindert, sonst würden Canvas-Graphen unscharf).
  document.addEventListener(
    "keydown",
    (e) => {
      if (!e.ctrlKey || e.altKey || e.metaKey) return;
      let next: number | null = null;
      if (e.key === "+" || e.key === "=" || e.code === "NumpadAdd") next = settings.fontSize + 1;
      else if (e.key === "-" || e.code === "NumpadSubtract") next = settings.fontSize - 1;
      else if (e.key === "0" || e.code === "Numpad0") next = FONT_DEFAULT;
      if (next === null) return;
      e.preventDefault();
      status(`Schriftgrösse: ${setFontSize(next)} px`, "ok");
    },
    true,
  );
  // Strg + Mausrad würde den WebView zoomen
  document.addEventListener(
    "wheel",
    (e) => {
      if (e.ctrlKey) e.preventDefault();
    },
    { passive: false },
  );

  // In der fertigen App das Browser-Kontextmenü (Zurück/Neu laden/Untersuchen)
  // ausblenden – ausser in Eingabefeldern und der Konsole (Kopieren).
  if (isTauri && import.meta.env.PROD) {
    document.addEventListener("contextmenu", (e) => {
      const t = e.target as HTMLElement;
      if (!t.closest("input, textarea, .console-body")) e.preventDefault();
    });
  }

  void initBackend().then(async () => {
    // config.json (Monitor-Ziele, WoL-Geräte …) laden – ein Hinweis (z. B. kaputte Datei) kommt in die Statusleiste
    const [notice] = await Promise.all([loadConfig(), refreshAll()]);
    if (notice) status(notice, "error", APP_OWNER);
    // Datenordner nicht beschreibbar (portabel)? → Hinweis
    const loc = await backend.getDataLocation().catch(() => null);
    if (loc?.notice && !notice) status(loc.notice, "error", APP_OWNER);
    initUpdates(); // gemerkten Update-Hinweis zeigen, ggf. still prüfen (max. 1× pro 24 h)
    // Falls der WebView neu geladen wurde, während das Fenster kompakt war
    setCompactUi(await backend.getCompact().catch(() => false));
  });
}

main();
