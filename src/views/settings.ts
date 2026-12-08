// Modul „Einstellungen“:
//   DARSTELLUNG  Schriftgrösse
//   ALLGEMEIN    Standard-Ping-Ziel, Konsole-Höhe, Start-Ansicht
//   FENSTER      In den Tray minimieren, Mit Windows starten (nicht im portablen Modus)
//   DATEN        Wo liegen die Daten (portabel oder installiert) + „Ordner öffnen“
//   UPDATES      Beim Start prüfen, Jetzt prüfen
//   CPU-TEMPERATUR  PawnIO: Zustand, Installieren / Deinstallieren (Zustand erst beim Öffnen)
//   INFO         Version, Windows, Tasten
import { backend, errorText } from "../api";
import { config, onConfigChange, updateConfig } from "../config";
import { MODULES } from "../modules";
import { nav } from "../nav";
import { registerCommand, registerCommands } from "../registry";
import {
  CONSOLE_LINES,
  DEFAULTS,
  FONT_DEFAULT,
  FONT_MAX,
  FONT_MIN,
  onSettingsChange,
  setFontSize,
  settings,
  updateSettings,
  type Settings,
} from "../settings";
import { onStateChange, state } from "../state";
import type { AutostartStatus, DataLocation } from "../types";
import { formatUnix, h, replaceChildren } from "../ui/dom";
import { confirmDialog } from "../ui/modal";
import { status } from "../ui/statusbar";
import { checkForUpdates, lastCheck } from "../ui/updates";
import { badge, checkbox, copyable, kvRow, pageHead, panel, radio, tbutton } from "../ui/widgets";
import { validateTarget } from "../validate";
import { windowsLabel } from "./overview";
import { pawnioCard } from "./pawnio";

const START_VIEWS: { value: Settings["startView"]; label: string }[] = [
  { value: "last", label: "Zuletzt verwendet" },
  ...MODULES.map((m) => ({ value: m.id, label: m.label })),
];

export function createSettings(): HTMLElement {
  const lookBody = h("div", { class: "card-body" });
  const generalBody = h("div", { class: "card-body" });
  const windowBody = h("div", { class: "card-body" });
  const dataBody = h("div", { class: "card-body" });
  const updateBody = h("div", { class: "card-body" });
  const infoBody = h("div", { class: "card-body" });
  const look = panel("DARSTELLUNG", {}, lookBody);
  const general = panel("ALLGEMEIN", {}, generalBody);
  const windowPanel = panel("FENSTER", {}, windowBody);
  const data = panel("DATEN", {}, dataBody);
  const updates = panel("UPDATES", {}, updateBody);
  const info = panel("INFO", {}, infoBody);
  // PawnIO immer hier (in Temps nur, wenn relevant) – Inhalt kommt aus views/pawnio.ts
  const pawnioPanel = panel("CPU-TEMPERATUR: PAWNIO", {});
  replaceChildren(pawnioPanel.body, h("span", { class: "dim" }, "Wird geprüft …"));
  pawnioCard(pawnioPanel.body);

  const resetBtn = tbutton("Auf Standard zurücksetzen", {
    onclick: async () => {
      const ok = await confirmDialog({
        title: "Einstellungen zurücksetzen?",
        message: "Schriftgrösse, Ping-Ziel, Konsole und Start-Ansicht werden auf die Standardwerte zurückgesetzt.",
        confirmText: "Zurücksetzen",
      });
      if (!ok) return;
      updateSettings({ ...DEFAULTS });
      renderLook();
      renderGeneral();
      renderUpdates();
      status("Einstellungen zurückgesetzt", "ok");
    },
  });
  const view = h(
    "section",
    { class: "view settings page-narrow", "data-view": "settings" },
    pageHead("sliders", "Einstellungen", [h("span", {}, "Darstellung, Fenster, Datenordner, Updates und PawnIO")], [], "gray"),
    h("div", { class: "stack" }, look.el, general.el, windowPanel.el, data.el, updates.el, pawnioPanel.el, info.el, h("div", {}, resetBtn)),
  );

  // --- DARSTELLUNG --------------------------------------------------------------
  const fontValue = h("span", { class: "plain" });
  const renderFont = () => {
    fontValue.textContent = `${settings.fontSize} px`;
  };
  const changeFont = (px: number) => {
    const v = setFontSize(px);
    status(`Schriftgrösse: ${v} px`, "ok");
  };
  function renderLook(): void {
    renderFont();
    replaceChildren(
      lookBody,
      kvRow(
        "Schriftgrösse",
        h(
          "span",
          { class: "row-actions" },
          tbutton("−", { title: "Kleiner (Strg −)", onclick: () => changeFont(settings.fontSize - 1) }),
          fontValue,
          tbutton("+", { title: "Grösser (Strg +)", onclick: () => changeFont(settings.fontSize + 1) }),
          tbutton("Standard", { title: `${FONT_DEFAULT} px (Strg 0)`, onclick: () => changeFont(FONT_DEFAULT) }),
        ),
        h("span", { class: "dim small" }, `${FONT_MIN}–${FONT_MAX} px · Strg +/−/0 · Stil: Mac OS X 10.4–10.6`),
      ),
    );
  }

  // --- ALLGEMEIN ------------------------------------------------------------------
  function renderGeneral(): void {
    const pingInput = h("input", {
      class: "tinput tinput-short",
      type: "text",
      value: settings.pingTarget,
      spellcheck: "false",
      autocomplete: "off",
      "aria-label": "Standard-Ping-Ziel",
    });
    const pingMsg = h("span", { class: "dim small" }, "Enter zum Speichern");
    const savePing = () => {
      const v = pingInput.value.trim();
      const err = validateTarget(v);
      if (err) {
        pingMsg.textContent = err;
        pingMsg.className = "tag-err small";
        return;
      }
      if (v !== settings.pingTarget) {
        updateSettings({ pingTarget: v });
        status(`Standard-Ping-Ziel: ${v}`, "ok");
      }
      pingMsg.textContent = "gespeichert";
      pingMsg.className = "tag-ok small";
    };
    pingInput.addEventListener("keydown", (e) => {
      if (e.key === "Enter") savePing();
    });
    pingInput.addEventListener("blur", savePing);

    const lines = radio(
      CONSOLE_LINES.map((n) => ({ value: String(n), label: `${n} Zeilen` })),
      String(settings.consoleLines),
      (v) => {
        updateSettings({ consoleLines: Number(v) });
        status(`Konsole: ${v} Zeilen`, "ok");
      },
    );
    const start = h("select", { class: "tselect", "aria-label": "Start-Ansicht" });
    for (const s of START_VIEWS) start.append(h("option", { value: s.value }, s.label));
    start.value = settings.startView;
    start.addEventListener("change", () => {
      updateSettings({ startView: start.value as Settings["startView"] });
      status(`Start-Ansicht: ${START_VIEWS.find((s) => s.value === start.value)?.label}`, "ok");
    });
    replaceChildren(
      generalBody,
      kvRow("Ping-Ziel", h("span", { class: "row-actions" }, pingInput, pingMsg)),
      kvRow("Konsole (Netz)", lines),
      kvRow("Start-Ansicht", h("span", { class: "select-wrap" }, start)),
    );
  }

  // --- FENSTER ----------------------------------------------------------------------
  let autostart: AutostartStatus | null = null;
  function renderWindow(): void {
    const tray = checkbox("Beim Schliessen in den Tray minimieren", config().closeToTray, (v) => {
      updateConfig({ closeToTray: v })
        .then(() => status(v ? "Schliessen minimiert jetzt in den Tray" : "Schliessen beendet Sys-Conf wieder", "ok"))
        .catch((e) => {
          status(errorText(e), "error");
          renderWindow();
        });
    });
    const auto = checkbox("Mit Windows starten", autostart?.enabled ?? false, (v) => {
      backend
        .autostartSet(v)
        .then((s) => {
          autostart = s;
          renderWindow();
          status(v ? "Autostart eingerichtet (startet minimiert im Tray)" : "Autostart entfernt", "ok");
        })
        .catch((e) => {
          status(errorText(e), "error");
          renderWindow();
        });
    });
    if (autostart && !autostart.supported) auto.disabled = true;
    replaceChildren(
      windowBody,
      kvRow("Schliessen", tray, h("span", { class: "dim small" }, "Beenden dann über das Tray-Menü (Rechtsklick auf das Symbol).")),
      kvRow(
        "Autostart",
        auto,
        autostart?.portable
          ? h("span", { class: "tag-warn small" }, "Im portablen Modus deaktiviert – ein USB-Stick steckt nicht immer.")
          : h("span", { class: "dim small" }, "Startet minimiert im Tray – immer OHNE Adminrechte."),
        autostart?.otherPath
          ? h("span", { class: "tag-warn small" }, "Ein Autostart-Eintrag zeigt auf eine andere sys-conf.exe – einschalten ersetzt ihn.")
          : null,
      ),
      kvRow("Kompaktmodus", h("span", { class: "dim small" }, "Toolbar-Button „Kompakt“ (im Modul Netz), Tray-Menü oder Strg+K")),
    );
  }

  // --- DATEN (portabel oder installiert) -----------------------------------------------
  let location: DataLocation | null = null;
  function renderData(): void {
    if (!location) {
      replaceChildren(dataBody, h("span", { class: "dim" }, "wird ermittelt …"));
      return;
    }
    const openBtn = tbutton("Ordner öffnen", {
      icon: "folder",
      onclick: () =>
        void backend
          .openDataFolder()
          .then(() => status("Datenordner im Explorer geöffnet", "ok"))
          .catch((e) => status(errorText(e), "error")),
    });
    replaceChildren(
      dataBody,
      kvRow(
        "Modus",
        location.portable
          ? h("span", { class: "row-actions" }, badge("PORTABEL"), "Ordner „Sys-Conf-Daten“ neben sys-conf.exe")
          : h("span", { class: "row-actions" }, badge("INSTALLIERT"), "im Benutzerprofil (%APPDATA%\\Sys-Conf)"),
      ),
      kvRow("Datenordner", copyable(location.dir), h("span", { class: "dim small" }, "config.json: Monitor-Ziele, WoL-Geräte, IP-Profile, Fenster")),
      kvRow(
        "WebView-Daten",
        location.webviewDir
          ? copyable(location.webviewDir)
          : h("span", { class: "dim" }, "Standard von Windows (%LOCALAPPDATA%\\app.sysconf.desktop)"),
        h("span", { class: "dim small" }, "Darstellung und Einstellungen dieser Seite"),
      ),
      location.notice ? kvRow("Hinweis", h("span", { class: "tag-warn wrap" }, location.notice)) : null,
      !location.portable
        ? kvRow("Portabel nutzen", h("span", { class: "dim small wrap" }, "Einen leeren Ordner „Sys-Conf-Daten“ neben sys-conf.exe anlegen (z. B. auf dem USB-Stick) und Sys-Conf neu starten."))
        : null,
      h("div", { class: "panel-actions" }, openBtn),
    );
  }

  // --- UPDATES ------------------------------------------------------------------------
  const updateMsg = h("span", { class: "dim" });
  function renderUpdates(): void {
    const auto = checkbox("Beim Start nach Updates suchen", settings.updateCheck, (v) => {
      updateSettings({ updateCheck: v });
      status(v ? "Update-Prüfung beim Start: ein (max. 1× pro Tag)" : "Update-Prüfung beim Start: aus", "ok");
    });
    const checkBtn = tbutton("Jetzt prüfen", {
      onclick: async () => {
        checkBtn.disabled = true;
        updateMsg.className = "dim";
        updateMsg.textContent = "prüfe …";
        const r = await checkForUpdates(true);
        updateMsg.className = r.ok ? "plain" : "tag-err";
        updateMsg.textContent = r.text;
        status(r.text, r.ok ? "ok" : "error");
        checkBtn.disabled = false;
        renderUpdates();
      },
    });
    const last = lastCheck();
    replaceChildren(
      updateBody,
      kvRow("Automatisch", auto, h("span", { class: "dim small" }, "höchstens 1× pro 24 h, Fehler werden dabei still ignoriert")),
      kvRow("Manuell", h("span", { class: "row-actions" }, checkBtn), updateMsg),
      kvRow("Zuletzt", last ? formatUnix(Math.floor(last / 1000)) : h("span", { class: "dim" }, "noch nie")),
      kvRow(
        "Quelle",
        h("span", { class: "row-actions" }, "GitHub-Releases (api.github.com)", badge("NUR HINWEIS")),
        h("span", { class: "dim small" }, "Kein automatischer Download – der Klick öffnet nur die Release-Seite."),
      ),
    );
  }

  // --- INFO ---------------------------------------------------------------------------
  function renderInfo(): void {
    replaceChildren(
      infoBody,
      kvRow("Version", `Sys-Conf ${__APP_VERSION__}`),
      kvRow("Windows", windowsLabel(state.windows)),
      kvRow("Öffentliche IP", "wird nur auf Klick über ipify.org abgefragt"),
      kvRow(
        "Tasten",
        "Strg+K Befehlspalette · Strg+1…7 Module · Strg+, Einstellungen · F5 neu laden · Strg +/−/0 Schriftgrösse",
        "Netz: F1–F4, F6–F9 Bereiche · Infos: F1–F4, F6 Reiter · Temps und Checks: F5 neu messen bzw. prüfen",
      ),
    );
  }

  // Schriftgrösse kann sich auch per Tastatur/Befehlspalette ändern
  onSettingsChange(renderFont);
  onConfigChange(renderWindow);
  onStateChange(renderInfo);

  // Befehlspalette: Schriftgrösse, Update-Prüfung, Datenordner
  registerCommands([
    { id: "setting.font.up", title: "Schrift grösser", category: "EINSTELLUNG", hint: "Strg +", keywords: "zoom schriftgrösse", run: () => changeFont(settings.fontSize + 1) },
    { id: "setting.font.down", title: "Schrift kleiner", category: "EINSTELLUNG", hint: "Strg −", keywords: "zoom schriftgrösse", run: () => changeFont(settings.fontSize - 1) },
    { id: "setting.font.reset", title: `Schrift Standard (${FONT_DEFAULT} px)`, category: "EINSTELLUNG", hint: "Strg 0", keywords: "zoom schriftgrösse zurücksetzen", run: () => changeFont(FONT_DEFAULT) },
    {
      id: "setting.datafolder",
      title: "Datenordner öffnen",
      category: "EINSTELLUNG",
      keywords: "portabel usb config appdata explorer",
      run: () => backend.openDataFolder().catch((e) => status(errorText(e), "error")),
    },
  ]);
  registerCommand({
    id: "setting.update",
    title: "Nach Updates suchen",
    category: "EINSTELLUNG",
    keywords: "version release neu",
    run: async () => {
      nav.show("settings");
      status("Suche nach Updates …");
      const r = await checkForUpdates(true);
      status(r.text, r.ok ? "ok" : "error");
      renderUpdates();
    },
  });

  renderLook();
  renderGeneral();
  renderWindow();
  renderData();
  renderUpdates();
  renderInfo();
  void backend
    .autostartGet()
    .then((s) => {
      autostart = s;
      renderWindow();
    })
    .catch(() => {});
  void backend
    .getDataLocation()
    .then((l) => {
      location = l;
      renderData();
    })
    .catch(() => {});
  return view;
}
