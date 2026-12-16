// Galerie-Beispiele des Moduls Einrichten (?gallery=1) – nur Anzeige, nichts wird ausgeführt.
import type { PerfRow } from "../../perfutil";
import { ACK_TEXT, LICENSE_TEXT } from "../../setuputil";
import type { LogInfo, PresetInfo, SetupPlan, SetupResult, UpdateItem } from "../../setuptypes";
import { h } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { status } from "../../ui/statusbar";
import { checkbox } from "../../ui/widgets";
import { pendingBar, settingRow } from "../power/parts";
import { appRow, programRow, rebootNotice } from "./parts";
import { logContent, presetBar } from "./presets";
import { setupPreview, setupResultView } from "./sheet";
import { searchingLine, updatesTable } from "./updates";

type Section = (title: string, ...children: (Node | string | null)[]) => HTMLElement;

const APP = { id: "bing_news", label: "Microsoft News", publisher: "Microsoft", summary: "Nachrichten von MSN.", win: "both" as const, note: null, locked: null };
const XBOX = { id: "xbox", label: "Xbox-App", publisher: "Microsoft", summary: "Spiele-Store und Xbox-Konto.", win: "both" as const, note: "Kann die Anmeldung in Spielen betreffen.", locked: null };
const COPILOT = { id: "copilot", label: "Microsoft Copilot", publisher: "Microsoft", summary: "KI-Assistent von Microsoft.", win: "w11" as const, note: null, locked: null };

const SETTING: PerfRow = {
  key: "explorer.file_ext",
  ids: ["explorer.file_ext"],
  label: "Dateiendungen anzeigen",
  help: "Der Explorer zeigt Endungen wie .pdf oder .exe – so erkennt man getarnte Dateien.",
  kind: "toggle",
  group: "shell",
  value: { k: "bool", v: false },
  mixed: false,
  unset: true,
  avail: "ok",
  why: "",
  admin: false,
  relogin: false,
  win11Only: false,
  options: [],
};

const PRESETS: PresetInfo[] = [
  { file: "builtin:fresh", name: "Frischer Laptop (Vorschlag)", description: "Vorschlag von Sys-Conf: Datenschutz-Schalter aus, Dateiendungen sichtbar, unkritische Apps entfernen. Keine Programme.", builtin: true, settings: 5, apps: 8, programs: 0, error: null },
  { file: "Büro.sysconf-preset.json", name: "Büro", description: "", builtin: false, settings: 2, apps: 3, programs: 4, error: null },
  { file: "Alt.sysconf-preset.json", name: "Alt", description: "", builtin: false, settings: 0, apps: 0, programs: 0, error: "Dieses Preset stammt von einer neueren Sys-Conf-Version (Format 2)." },
];

const PLAN: SetupPlan = {
  id: 1,
  allUsers: false,
  admin: false,
  settingsCount: 2,
  appsCount: 2,
  programsCount: 2,
  notes: ["Nur für dein Konto: Andere Benutzer auf diesem PC behalten die Apps.", "Mindestens ein Programm stammt aus dem Preset und steht nicht in der Liste von Sys-Conf – bitte prüfen, ob du ihm vertraust."],
  steps: [
    { kind: "einstellung", id: "privacy.advertising_id", label: "Werbe-ID für personalisierte Werbung", publisher: "", fromText: "an", toText: "aus", action: "change", reason: "", notes: [], custom: false, uiGroup: null },
    { kind: "einstellung", id: "explorer.file_ext", label: "Dateiendungen anzeigen", publisher: "", fromText: "nicht gesetzt (Windows-Standard: aus)", toText: "an", action: "change", reason: "", notes: ["wirkt im nächsten Explorer-Fenster (sonst nach erneuter Anmeldung)"], custom: false, uiGroup: null },
    { kind: "einstellung", id: "privacy.tailored", label: "Individuelle Erlebnisse mit Diagnosedaten", publisher: "", fromText: "an", toText: "aus", action: "skip", reason: "Durch Richtlinie festgelegt – Sys-Conf ändert das nicht.", notes: [], custom: false, uiGroup: null },
    { kind: "appEntfernen", id: "bing_news", label: "Microsoft News", publisher: "Microsoft", fromText: "", toText: "", action: "change", reason: "", notes: [], custom: false, uiGroup: null },
    { kind: "appEntfernen", id: "xbox", label: "Xbox-App", publisher: "Microsoft", fromText: "", toText: "", action: "change", reason: "", notes: ["Kann die Anmeldung in Spielen betreffen."], custom: false, uiGroup: null },
    { kind: "programmInstallieren", id: "7zip.7zip", label: "7-Zip", publisher: "Igor Pavlov", fromText: "", toText: "", action: "change", reason: "", notes: [], custom: false, uiGroup: null },
    { kind: "programmInstallieren", id: "MusterAG.Zeiterfassung", label: "MusterAG.Zeiterfassung", publisher: "aus dem Preset, nicht von Sys-Conf geprüft", fromText: "", toText: "", action: "change", reason: "", notes: [], custom: true, uiGroup: null },
    { kind: "programmInstallieren", id: "cmd /c calc", label: "cmd /c calc", publisher: "", fromText: "", toText: "", action: "skip", reason: "Ungültige Paket-ID – wird nie ausgeführt.", notes: [], custom: false, uiGroup: null },
  ],
};

const RESULT: SetupResult = {
  snapshotId: "s1",
  snapshotError: null,
  cancelled: false,
  done: 3,
  failed: 2,
  reboot: true,
  logError: null,
  rows: [
    { kind: "einstellung", id: "privacy.advertising_id", label: "Werbe-ID für personalisierte Werbung", result: "done", reason: "", fromText: "an", toText: "aus", output: "", needsAdmin: false, uiGroup: null },
    { kind: "appEntfernen", id: "bing_news", label: "Microsoft News", result: "done", reason: "", fromText: "", toText: "", output: "", needsAdmin: false, uiGroup: null },
    { kind: "appEntfernen", id: "copilot", label: "Microsoft Copilot", result: "failed", reason: "Windows hat das Entfernen abgelehnt. Manche Apps gehören fest zu Windows und lassen sich nicht entfernen.", fromText: "", toText: "", output: "", needsAdmin: false, uiGroup: null },
    { kind: "programmInstallieren", id: "7zip.7zip", label: "7-Zip", result: "alreadyDone", reason: "Schon installiert – keine Aktualisierung nötig.", fromText: "", toText: "", output: "Ein vorhandenes Paket wurde bereits installiert.", needsAdmin: false, uiGroup: null },
    { kind: "programmInstallieren", id: "VideoLAN.VLC", label: "VLC media player", result: "rebootNeeded", reason: "Installiert – zum Abschluss ist ein Neustart nötig. Sys-Conf startet nicht neu.", fromText: "", toText: "", output: "Erfolgreich installiert.", needsAdmin: false, uiGroup: null },
    { kind: "programmInstallieren", id: "Mozilla.Firefox.de", label: "Mozilla Firefox (Deutsch)", result: "failed", reason: "Keine Internetverbindung. Bitte verbinden und erneut versuchen.", fromText: "", toText: "", output: "Installation fehlgeschlagen mit Exitcode: 0x8a150107", needsAdmin: false, uiGroup: null },
    { kind: "programmInstallieren", id: "Google.Chrome", label: "Google Chrome", result: "failed", reason: "Die Datei beim Hersteller passt nicht zur Prüfsumme in winget, meist weil gerade eine neue Version erschienen ist. Nicht installiert. Später erneut versuchen oder von der Herstellerseite laden.", fromText: "", toText: "", output: "Installation fehlgeschlagen mit Exitcode: 0x8a150011", needsAdmin: false, uiGroup: null },
    { kind: "programmInstallieren", id: "Brave.Brave", label: "Brave", result: "skipped", reason: "Angehalten – nicht ausgeführt.", fromText: "", toText: "", output: "", needsAdmin: false, uiGroup: null },
  ],
};

const LOG: LogInfo = {
  hiddenForeign: 2,
  notice: null,
  entries: [
    { at: 1_796_630_460, kind: "programmInstallieren", label: "7-Zip", id: "7zip.7zip", result: "done", reason: "Installiert." },
    { at: 1_796_630_400, kind: "appEntfernen", label: "Microsoft Copilot", id: "copilot", result: "failed", reason: "Windows hat das Entfernen abgelehnt." },
    { at: 1_796_630_380, kind: "einstellung", label: "Dateiendungen anzeigen", id: "explorer.file_ext", result: "done", reason: "" },
  ],
};

const UPDATES: UpdateItem[] = [
  { title: "2026-12 Kumulatives Update für Windows 11 Version 25H2 (KB5071234)", kb: "KB5071234", category: "security", size: 912_000_000, reboot: true },
  { title: "Intel Corporation - Display - 32.0.101.6874", kb: null, category: "driver", size: 478_000_000, reboot: true },
  { title: "Security Intelligence-Update für Microsoft Defender Antivirus", kb: "KB2267602", category: "other", size: null, reboot: false },
];

/** Galerie: öffnet nichts */
const OPENER = { urls: new Map([["vendor-chrome", "https://www.google.com/chrome/"]]), onOpen: async () => (status("Galerie: nichts geöffnet"), null) };
const VENDOR = { linkFor: (id: string) => (id === "Google.Chrome" ? "vendor-chrome" : id === "Mozilla.Firefox.de" ? "vendor-firefox" : null), opener: OPENER };

const sheet = (content: HTMLElement, ic: "window" | "report" = "window") => h("div", { class: "sheet sheet-wide perf-sheet gallery-sheet" }, h("div", { class: "sheet-icon ic-dark" }, icon(ic)), h("div", { class: "sheet-main" }, content));

export function setupGallery(section: Section): HTMLElement[] {
  const toast = () => status("Galerie: nur vorgemerkt, nichts ausgeführt");
  const acks = h(
    "div",
    { class: "setup-acks" },
    checkbox(`Apps: ${ACK_TEXT}`, true, toast),
    checkbox(`Programme: ${ACK_TEXT}`, false, toast),
    checkbox(LICENSE_TEXT, false, toast),
  );
  return [
    section(
      "EINRICHTEN: APPS-ZEILEN (AN · AUSGEGRAUT · GESPERRT · NUR MIT ADMIN · WINDOWS ERLAUBT ES NICHT)",
      appRow(APP, true, toast),
      appRow(XBOX, false),
      appRow({ ...APP, id: "x", label: "Microsoft Wetter", summary: "Wetter von MSN." }, false, toast, "locked"),
      appRow({ ...APP, id: "y", label: "Microsoft To Do", summary: "Aufgabenlisten mit Microsoft-Konto." }, false, toast, "admin"),
      appRow(COPILOT, false, toast, "refused"),
    ),
    section(
      "EINRICHTEN: PROGRAMME-ZEILEN (KURATIERT · AUS PRESET · UNGÜLTIGE ID · NICHT VERFÜGBAR)",
      programRow({ id: "7zip.7zip", name: "7-Zip", publisher: "Igor Pavlov", summary: "Packprogramm (ZIP, 7z, RAR entpacken)." }, true, toast),
      programRow({ id: "MusterAG.Zeiterfassung", name: "MusterAG.Zeiterfassung", publisher: "", summary: "" }, true, toast, "preset"),
      programRow({ id: "cmd /c calc", name: "cmd /c calc", publisher: "", summary: "" }, false, toast, "invalid"),
      programRow({ id: "VideoLAN.VLC", name: "VLC media player", publisher: "VideoLAN", summary: "Spielt fast alle Video- und Audioformate." }, false, toast, "unavailable"),
    ),
    section(
      "EINRICHTEN: BROWSER-ZEILEN (HERSTELLERSEITE · NUR DIESES KONTO · HINWEIS)",
      programRow({ id: "Google.Chrome", name: "Google Chrome", publisher: "Google LLC", summary: "Webbrowser von Google.", link: "vendor-chrome", scope: "machine" }, true, toast, "curated", OPENER),
      programRow({ id: "MullvadVPN.MullvadBrowser", name: "Mullvad Browser", publisher: "Mullvad VPN", summary: "Browser mit starkem Schutz der Privatsphäre (auf Basis von Tor Browser).", note: "Wird nur für das aktuelle Konto installiert", link: "vendor-mullvad", scope: "user" }, false, toast, "curated", OPENER),
      programRow({ id: "ImputNet.Helium", name: "Helium", publisher: "The Helium Authors", summary: "Schlanker Browser auf Basis von Chromium, ohne Werbung und Telemetrie.", note: "Junges Projekt (Version 0.x)", link: "vendor-helium", scope: "user" }, false, toast, "curated", OPENER),
    ),
    section("EINRICHTEN: EINSTELLUNGS-ZEILE", settingRow(SETTING, { onChange: toast }), settingRow(SETTING, { pending: { k: "bool", v: true }, onChange: toast })),
    section("EINRICHTEN: PRESET-LEISTE", presetBar(PRESETS, "builtin:fresh", { onPick: toast, onImport: toast, onSave: toast, canSave: true })),
    section("EINRICHTEN: VORGEMERKTE ÄNDERUNGEN", pendingBar("12 Änderungen vorgemerkt", toast, toast)),
    section("EINRICHTEN: ANWENDEN-SHEET (DREI GRUPPEN, HÄKCHEN)", sheet(h("div", {}, h("div", { class: "sheet-title" }, "Das wird ausgeführt"), setupPreview(PLAN), acks))),
    section("EINRICHTEN: ERGEBNISLISTE", sheet(h("div", {}, h("div", { class: "sheet-title" }, "Ergebnis"), setupResultView(RESULT, VENDOR)))),
    section("EINRICHTEN: PROTOKOLL", sheet(h("div", {}, h("div", { class: "sheet-title" }, "Protokoll"), logContent(LOG)), "report")),
    section("EINRICHTEN: UPDATES (SUCHE LÄUFT, LISTE)", searchingLine(12, toast), updatesTable(UPDATES)),
    section("EINRICHTEN: NEUSTART NÖTIG", rebootNotice()),
  ];
}
