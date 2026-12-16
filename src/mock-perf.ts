// Mock für das Modul Leistung (nur im Browser, `npm run dev`). Es wird NICHTS am System
// geschrieben – ein Speicher im Frontend wird verändert, damit man Vormerken, Sheet, Ergebnis
// und Rückgängig ohne Risiko ansehen kann.
//
//   ?perf=win11 (Standard) | win10 | custom | policy | history | partial | fail | drift
//     win10    kein Energiemodus → Rückfall auf Energiesparpläne
//     custom   Einstellungen passen zu keinem Modus („Benutzerdefiniert“)
//     policy   einige Zeilen durch Richtlinie gesperrt
//     history  mit Verlauf (3 eigene Snapshots, 2 von anderen PCs ausgeblendet)
//     partial  Anwenden mit Teilerfolg (Zugriff verweigert, Wert zurückgedreht)
//     fail     Snapshot nicht schreibbar → nichts wird geändert
//     drift    Abweichung seit der letzten Änderung
//   ?autostart=many|none|broken · ?extras=win10|win11 · ?admin=1 · ?win=10 · ?battery=none
import { events } from "./events";
import { MODE_LABEL, sameValue, valueLabel } from "./perfutil";
import type {
  ApplyResult,
  Avail,
  Caps,
  Drift,
  ModeId,
  ModeInfo,
  OutcomeRow,
  PerfGroup,
  PerfKind,
  PerfOpt,
  PerfState,
  PerfValue,
  Plan,
  PlanRequest,
  PlanStep,
  SettingState,
  SnapInfo,
  StartupEntry,
  StartupSource,
} from "./perftypes";

const params = new URLSearchParams(location.search);
const scenario = params.get("perf") ?? "win11";
const win10 = scenario === "win10" || params.get("win") === "10";
const admin = params.get("admin") === "1";
const battery = params.get("battery") !== "none";
const extrasWin10 = (params.get("extras") ?? (win10 ? "win10" : "win11")) === "win10";
const autostart = params.get("autostart") ?? "normal";
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));
const now = () => Math.floor(Date.now() / 1000);

const B = (v: boolean): PerfValue => ({ k: "bool", v });
const N = (v: number): PerfValue => ({ k: "num", v });
const G = (v: string): PerfValue => ({ k: "guid", v });
const UNSET: PerfValue = { k: "unset" };

const MODE_EFF = "961cc777-2547-4f9d-8174-7d86181b8a7a";
const MODE_BAL = "00000000-0000-0000-0000-000000000000";
const MODE_PERF = "ded574b5-45a0-4f42-8737-46345c09c238";
const SCH_BAL = "381b4222-f694-41f0-9685-ff5bb260df2e";
const SCH_SAVER = "a1841308-3541-4fab-bc81-f71556f20b4a";
const SCH_HIGH = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const TIMEOUTS = [60, 120, 180, 300, 600, 900, 1200, 1800, 3600, 7200, 10800, 0];
const timeoutOpts: PerfOpt[] = TIMEOUTS.map((t) => ({ value: N(t), label: t === 0 ? "nie" : t < 3600 ? `${t / 60} Min` : `${t / 3600} Std` }));
const modeOpts: PerfOpt[] = [
  { value: G(MODE_EFF), label: "Beste Energieeffizienz" },
  { value: G(MODE_BAL), label: "Ausgewogen" },
  { value: G(MODE_PERF), label: "Beste Leistung" },
];
const schemeOpts: PerfOpt[] = [
  { value: G(SCH_BAL), label: "Ausgewogen" },
  { value: G(SCH_HIGH), label: "Höchstleistung" },
  ...(win10 ? [{ value: G(SCH_SAVER), label: "Energiesparmodus" }] : []),
  { value: G("6fecc5ae-f350-48a5-b669-b472cb895ccf"), label: "Lenovo Energiesparen" },
];

interface Def {
  id: string;
  group: PerfGroup;
  label: string;
  help: string;
  kind: PerfKind;
  value: PerfValue;
  admin?: boolean;
  win11?: boolean;
  batteryOnly?: boolean;
  relogin?: boolean;
  uiGroup?: string;
  /** Registry-Wert: fehlt = dieser Standard */
  defaultOn?: boolean;
  options?: PerfOpt[];
}

const POWER_HELP = "Gilt für den aktiven Energiesparplan.";
const fx = (id: string, label: string, help: string, v = true): Def => ({ id, group: "visual", label, help, kind: "toggle", value: B(v) });

const DEFS: Def[] = [
  { id: "power.scheme", group: "power", label: "Energiesparplan", help: "Aktiver Plan von Windows. Sys-Conf wählt nur unter vorhandenen Plänen, legt keine an und löscht keine.", kind: "scheme", value: G(SCH_BAL), options: schemeOpts },
  { id: "power.mode.ac", group: "power", label: "Energiemodus am Netz", help: "Windows-Energiemodus (Einstellungen → System → Energie).", kind: "mode", value: G(MODE_BAL), win11: true, options: modeOpts },
  { id: "power.mode.dc", group: "power", label: "Energiemodus im Akkubetrieb", help: "Windows-Energiemodus (Einstellungen → System → Energie).", kind: "mode", value: G(MODE_BAL), win11: true, batteryOnly: true, options: modeOpts },
  { id: "power.display.ac", group: "power", label: "Bildschirm ausschalten nach (Netz)", help: POWER_HELP, kind: "minutes", value: N(600), options: timeoutOpts },
  { id: "power.display.dc", group: "power", label: "Bildschirm ausschalten nach (Akku)", help: POWER_HELP, kind: "minutes", value: N(300), batteryOnly: true, options: timeoutOpts },
  { id: "power.sleep.ac", group: "power", label: "Standby (Energie sparen) nach (Netz)", help: POWER_HELP, kind: "minutes", value: N(1800), options: timeoutOpts },
  { id: "power.sleep.dc", group: "power", label: "Standby (Energie sparen) nach (Akku)", help: POWER_HELP, kind: "minutes", value: N(900), batteryOnly: true, options: timeoutOpts },
  {
    id: "power.faststart",
    group: "power",
    label: "Schnellstart",
    help: "Schnellstart lässt „Herunterfahren“ den Rechner nicht ganz zurücksetzen. Aus kann Probleme nach Updates und mit Treibern vermeiden, der Start dauert dann etwas länger. Microsoft empfiehlt, ihn eingeschaltet zu lassen.",
    kind: "toggle",
    value: B(true),
    admin: true,
    defaultOn: true,
  },
  fx("visual.uieffects", "Oberflächen-Effekte allgemein", "Hauptschalter von Windows: Ist er aus, bleiben Menü-, Quickinfo-, Listen- und Mauszeiger-Effekte aus, egal wie sie einzeln stehen."),
  fx("visual.clientanim", "Animationen in Fenstern und Steuerelementen", "Z. B. weiche Übergänge in Fenstern und Schaltflächen."),
  fx("visual.minmax", "Fenster beim Minimieren und Maximieren animieren", "Fenster „fliegen“ in die Taskleiste und zurück.", scenario !== "custom"),
  fx("visual.menuanim", "Menüs ein- oder ausblenden", "Menüs gleiten oder blenden ein, statt sofort zu erscheinen."),
  fx("visual.selectionfade", "Menüeinträge nach dem Klicken ausblenden", "Der gewählte Menüeintrag verblasst langsam."),
  fx("visual.tooltipanim", "Quickinfos ein- oder ausblenden", "Kleine Hinweise beim Zeigen mit der Maus blenden ein."),
  fx("visual.combo", "Dropdown-Listen aufklappen", "Auswahllisten klappen animiert auf."),
  fx("visual.listscroll", "Sanftes Scrollen in Listen", "Listen scrollen weich statt zeilenweise."),
  fx("visual.dropshadow", "Schatten unter Fenstern", "Fenster werfen einen Schatten.", scenario !== "custom"),
  fx("visual.cursorshadow", "Schatten unter dem Mauszeiger", "Der Mauszeiger wirft einen Schatten."),
  fx("visual.dragfull", "Fensterinhalt beim Ziehen anzeigen", "Beim Verschieben wird das ganze Fenster gezeichnet statt nur ein Rahmen."),
  { id: "visual.fontsmoothing", group: "visual", label: "Bildschirmschriftarten glätten", help: "Für die Lesbarkeit wichtig – Sys-Conf zeigt den Zustand nur an und ändert ihn nie.", kind: "info", value: B(true) },
  {
    id: "visual.transparency",
    group: "visual",
    label: "Transparenzeffekte",
    help: "Durchscheinende Taskleiste, Startmenü und Fensterflächen. Folgt die Taskleiste nicht sofort: nach erneuter Anmeldung.",
    kind: "toggle",
    value: UNSET,
    defaultOn: true,
  },
  ...["338393", "353694", "353696"].map(
    (n): Def => ({
      id: `extras.suggested.${n}`,
      group: "extras",
      label: "Vorgeschlagene Inhalte in den Einstellungen",
      help: "Windows blendet in der Einstellungen-App Vorschläge und Werbung für eigene Dienste ein.",
      kind: "toggle",
      value: UNSET,
      defaultOn: true,
      uiGroup: "extras.suggested",
    }),
  ),
  { id: "extras.gamemode", group: "extras", label: "Spielmodus", help: "Windows bevorzugt laufende Spiele und hält Hintergrundarbeit zurück. Auf Arbeitsgeräten meist ohne Nutzen.", kind: "toggle", value: B(true), win11: true, defaultOn: true },
  // --- Modul Einrichten (Etappe 5): dieselbe Whitelist, dieselben IDs wie setup/settings.rs ---
  { id: "privacy.advertising_id", group: "privacy", label: "Werbe-ID für personalisierte Werbung", help: "Apps dürfen eine Werbe-ID nutzen, um dir passende Werbung zu zeigen.", kind: "toggle", value: B(true) },
  { id: "privacy.tailored", group: "privacy", label: "Individuelle Erlebnisse mit Diagnosedaten", help: "Microsoft nutzt deine Diagnosedaten für persönliche Tipps, Werbung und Empfehlungen.", kind: "toggle", value: UNSET },
  { id: "privacy.inking", group: "privacy", label: "Freihand- und Eingabeerkennung verbessern", help: "Windows schickt Freihand- und Tippdaten an Microsoft, um die Erkennung zu verbessern.", kind: "toggle", value: B(true) },
  { id: "privacy.language_list", group: "privacy", label: "Websites dürfen meine Sprachliste abrufen", help: "Websites erfahren, welche Sprachen du eingestellt hast, um Inhalte passend anzuzeigen.", kind: "toggle", value: UNSET, defaultOn: true },
  { id: "privacy.track_progs", group: "privacy", label: "App-Starts für Start und Suche merken", help: "Windows merkt sich, welche Apps du startest, und passt Startmenü und Suche daran an.", kind: "toggle", value: B(true) },
  { id: "explorer.file_ext", group: "shell", label: "Dateiendungen anzeigen", help: "Der Explorer zeigt Endungen wie .pdf oder .exe – so erkennt man getarnte Dateien.", kind: "toggle", value: UNSET, defaultOn: false },
  { id: "explorer.hidden", group: "shell", label: "Versteckte Dateien und Ordner anzeigen", help: "Geschützte Systemdateien bleiben trotzdem ausgeblendet (die fasst Sys-Conf nie an).", kind: "toggle", value: B(false), defaultOn: false },
  { id: "explorer.launch_this_pc", group: "shell", label: "Explorer öffnet „Dieser PC“", help: "Ein neues Explorer-Fenster zeigt die Laufwerke statt „Start“ bzw. „Schnellzugriff“.", kind: "toggle", value: UNSET, defaultOn: false },
  { id: "taskbar.align_left", group: "shell", label: "Taskleiste links ausrichten", help: "Startknopf und Apps stehen links statt in der Mitte – wie bei Windows 10.", kind: "toggle", value: UNSET, win11: true, defaultOn: false },
  { id: "taskbar.search", group: "shell", label: "Suche in der Taskleiste", help: "Wie die Suche in der Taskleiste erscheint.", kind: "choice", value: N(2), win11: true, options: [{ value: N(0), label: "ausgeblendet" }, { value: N(1), label: "nur Symbol" }, { value: N(2), label: "Suchfeld" }] },
  { id: "taskbar.taskview", group: "shell", label: "Knopf „Aufgabenansicht“ in der Taskleiste", help: "Zeigt den Knopf für die Übersicht aller Fenster und Desktops.", kind: "toggle", value: B(true), win11: true },
  { id: "start.recommendations", group: "shell", label: "Empfehlungen im Startmenü (Tipps, neue Apps)", help: "Windows zeigt im Startmenü Tipps, Verknüpfungen und neue Apps. Wirkung je nach Build verschieden.", kind: "toggle", value: B(true), win11: true },
];

/** IDs der Mock-Einstellungen (Test: gleich wie die Whitelist in Rust) */
export const MOCK_SETTING_IDS = (): string[] => DEFS.map((d) => d.id);

/** aktuelle Rohwerte (das „System“ des Mocks) */
const values = new Map<string, PerfValue>(DEFS.map((d) => [d.id, d.value]));
const POLICY = new Set([
  ...(scenario === "policy" ? ["power.faststart", "power.display.ac", "extras.suggested.338393", "extras.suggested.353694", "extras.suggested.353696"] : []),
  // Einrichten: ?setup=policy sperrt Datenschutz- und Taskleisten-Zeilen (Richtlinie, nur gelesen)
  ...(params.get("setup") === "policy" ? ["privacy.advertising_id", "privacy.tailored", "taskbar.search"] : []),
]);

// --- Autostart ---------------------------------------------------------------------------------
const OFF_RAW = (ts: number) => `03000000${(BigInt(ts + 11_644_473_600) * 10_000_000n).toString(16).padStart(16, "0").match(/../g)!.reverse().join("")}`;
const ON_RAW = "020000000000000000000000";
const SOURCE_LABEL: Record<StartupSource, string> = {
  hkcu: "Benutzer",
  hklm: "Alle Benutzer",
  hklm32: "Alle Benutzer (32-Bit)",
  userfolder: "Startordner",
  commonfolder: "Startordner (alle Benutzer)",
};

interface MockEntry {
  source: StartupSource;
  name: string;
  command: string;
  path: string;
  publisher: string | null;
  missing?: boolean | null;
  protected?: string;
}

function baseEntries(): MockEntry[] {
  if (autostart === "none") return [];
  const list: MockEntry[] = [
    { source: "hkcu", name: "OneDrive", command: '"C:\\Users\\muster\\AppData\\Local\\Microsoft\\OneDrive\\OneDrive.exe" /background', path: "C:\\Users\\muster\\AppData\\Local\\Microsoft\\OneDrive\\OneDrive.exe", publisher: "Microsoft Corporation" },
    { source: "hkcu", name: "com.squirrel.Teams.Teams", command: "C:\\Users\\muster\\AppData\\Local\\Microsoft\\Teams\\Update.exe --processStart \"Teams.exe\" --process-start-args \"--system-initiated\"", path: "C:\\Users\\muster\\AppData\\Local\\Microsoft\\Teams\\Update.exe", publisher: "Microsoft Corporation" },
    { source: "hkcu", name: "Spotify", command: '"C:\\Users\\muster\\AppData\\Roaming\\Spotify\\Spotify.exe" --autostart --minimized', path: "C:\\Users\\muster\\AppData\\Roaming\\Spotify\\Spotify.exe", publisher: "Spotify Ltd" },
    { source: "hkcu", name: "Sys-Conf", command: '"D:\\Tools\\sys-conf.exe" --tray', path: "D:\\Tools\\sys-conf.exe", publisher: null, protected: "Autostart von Sys-Conf – wird in den Einstellungen geschaltet." },
    { source: "hklm", name: "SecurityHealth", command: "%windir%\\system32\\SecurityHealthSystray.exe", path: "C:\\Windows\\system32\\SecurityHealthSystray.exe", publisher: "Microsoft Corporation", protected: "Windows-Komponente (Windows-Sicherheit) – nicht ändern." },
    { source: "hklm", name: "RtkAudUService", command: '"C:\\Windows\\System32\\DriverStore\\FileRepository\\realtekservice.inf_amd64_1a2b\\RtkAudUService64.exe" -background', path: "C:\\Windows\\System32\\DriverStore\\FileRepository\\realtekservice.inf_amd64_1a2b\\RtkAudUService64.exe", publisher: "Realtek Semiconductor" },
    { source: "hklm", name: "Logitech Download Assistant", command: "C:\\Windows\\system32\\rundll32.exe C:\\Windows\\System32\\LogiLDA.dll,LogiFetch", path: "C:\\Windows\\system32\\rundll32.exe", publisher: "Logitech, Inc." },
    { source: "hklm32", name: "Adobe Acrobat Synchronizer", command: '"C:\\Program Files (x86)\\Adobe\\Acrobat DC\\Acrobat\\AdobeCollabSync.exe"', path: "C:\\Program Files (x86)\\Adobe\\Acrobat DC\\Acrobat\\AdobeCollabSync.exe", publisher: "Adobe Inc." },
    { source: "userfolder", name: "Zoom.lnk", command: "C:\\Users\\muster\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Zoom.lnk", path: "C:\\Users\\muster\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Zoom.lnk", publisher: null, missing: false },
    { source: "commonfolder", name: "Logitech Options.lnk", command: "C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\StartUp\\Logitech Options.lnk", path: "C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\StartUp\\Logitech Options.lnk", publisher: null, missing: false },
  ];
  if (autostart === "broken") {
    list.push({ source: "hkcu", name: "AltesTool", command: '"C:\\Tools\\alt\\helper.exe" -q', path: "C:\\Tools\\alt\\helper.exe", publisher: null, missing: true });
    list.push({ source: "hkcu", name: "NetzTool", command: "\\\\server\\share\\tool.exe", path: "\\\\server\\share\\tool.exe", publisher: null, missing: null });
    list.push({ source: "hkcu", name: "Komisch", command: '"C:\\Tools\\komisch.exe"', path: "C:\\Tools\\komisch.exe", publisher: "Unbekannt GmbH" });
  }
  if (autostart === "many") {
    for (let i = 1; i <= 36; i++) list.push({ source: i % 3 ? "hkcu" : "hklm", name: `Hilfsprogramm ${String(i).padStart(2, "0")}`, command: `"C:\\Program Files\\Vendor${i}\\helper${i}.exe" --tray`, path: `C:\\Program Files\\Vendor${i}\\helper${i}.exe`, publisher: i % 4 ? `Hersteller ${i} AG` : null });
  }
  return list;
}

const ENTRIES = baseEntries();
const startupId = (e: MockEntry) => `startup:${e.source === "userfolder" ? "ufolder" : e.source === "commonfolder" ? "cfolder" : e.source}:${e.name}`;
for (const e of ENTRIES) {
  const off = e.name === "com.squirrel.Teams.Teams" || e.name === "Zoom.lnk" || e.name.endsWith("07");
  values.set(startupId(e), off ? { k: "raw", v: OFF_RAW(now() - 86400 * 20) } : e.name === "Komisch" ? { k: "raw", v: "0500" } : UNSET);
}

function rawEnabled(v: PerfValue | undefined): boolean | null {
  if (!v || v.k === "unset") return true;
  if (v.k !== "raw" || v.v.length !== 24) return null;
  const flag = parseInt(v.v.slice(0, 2), 16);
  if (![2, 3, 6, 7].includes(flag) || v.v.slice(2, 8) !== "000000") return null;
  return (flag & 1) === 0;
}

// --- Zustand -------------------------------------------------------------------------------------

function caps(): Caps {
  return { powerMode: !win10, battery, admin, win11: !win10, build: win10 ? 19045 : 26100, balancedActive: sameValue(values.get("power.scheme"), G(SCH_BAL)), hibernate: true };
}

function settingOf(d: Def): SettingState | null {
  if (d.batteryOnly && !battery) return null;
  const raw = values.get(d.id) ?? null;
  let avail: Avail = "ok";
  let why = "";
  if ((d.win11 && win10) || (d.id === "extras.gamemode" && extrasWin10)) {
    avail = "missing";
    why = d.kind === "mode" ? "Den Windows-Energiemodus gibt es auf diesem System nicht – hier werden Energiesparpläne umgestellt." : "Gibt es erst ab Windows 11.";
  } else if (d.kind === "info") {
    avail = "readonly";
    why = "Wird nur angezeigt – Sys-Conf ändert das nie.";
  } else if (POLICY.has(d.id)) {
    avail = "policy";
    why = "Durch Richtlinie festgelegt – Sys-Conf ändert das nicht.";
  } else if (d.admin && !admin) {
    avail = "admin";
    why = "Nur mit Adminrechten änderbar.";
  }
  const value = avail === "missing" ? null : raw;
  const effective = value?.k === "unset" ? (d.defaultOn === undefined ? null : B(d.defaultOn)) : value;
  return {
    id: d.id,
    group: d.group,
    label: d.label,
    help: d.help,
    kind: d.kind,
    value,
    effective,
    avail,
    why,
    admin: !!d.admin,
    relogin: !!d.relogin,
    win11Only: !!d.win11,
    unsettable: d.defaultOn !== undefined,
    options: d.options ?? [],
    uiGroup: d.uiGroup ?? null,
  };
}

function entries(): StartupEntry[] {
  const list = ENTRIES.map((e): StartupEntry => {
    const raw = values.get(startupId(e)) ?? UNSET;
    return {
      id: startupId(e),
      name: e.name,
      command: e.command,
      path: e.path,
      publisher: e.publisher,
      source: e.source,
      sourceLabel: SOURCE_LABEL[e.source],
      enabled: rawEnabled(raw),
      fileMissing: e.missing === undefined ? false : e.missing,
      protected: e.protected ?? null,
      raw,
    };
  });
  return list.sort((a, b) => Number(a.enabled !== true) - Number(b.enabled !== true) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

function startupSetting(e: StartupEntry): SettingState {
  const machine = e.source === "hklm" || e.source === "hklm32" || e.source === "commonfolder";
  let avail: Avail = "ok";
  let why = "";
  if (e.enabled === null) {
    avail = "readonly";
    why = "Zustand unklar (unbekanntes Format) – Sys-Conf fasst den Eintrag nicht an.";
  } else if (e.protected) {
    avail = "readonly";
    why = e.protected;
  } else if (machine && !admin) {
    avail = "admin";
    why = "Gilt für alle Benutzer – nur mit Adminrechten änderbar.";
  }
  return {
    id: e.id,
    group: "startup",
    label: e.name,
    help: e.path,
    kind: "toggle",
    value: e.raw,
    effective: e.enabled === null ? null : B(e.enabled),
    avail,
    why,
    admin: machine,
    relogin: true,
    win11Only: false,
    unsettable: true,
    options: [],
    uiGroup: null,
  };
}

function allSettings(): SettingState[] {
  const out: SettingState[] = [];
  for (const d of DEFS) {
    const s = settingOf(d);
    if (s) out.push(s);
  }
  for (const e of entries()) out.push(startupSetting(e));
  return out;
}

const REDUCED = ["visual.clientanim", "visual.minmax", "visual.menuanim", "visual.selectionfade", "visual.tooltipanim", "visual.combo", "visual.listscroll", "visual.dropshadow", "visual.cursorshadow"];
const STANDARD = ["visual.uieffects", ...REDUCED, "visual.dragfull"];

function modes(c: Caps): ModeInfo[] {
  const ids: ModeId[] = ["saver", "balanced", "performance"];
  return ids.map((m) => {
    const targets: { id: string; value: PerfValue }[] = [];
    const notes: string[] = [];
    const guid = m === "saver" ? MODE_EFF : m === "balanced" ? MODE_BAL : MODE_PERF;
    const scheme = m === "saver" ? SCH_SAVER : m === "balanced" ? SCH_BAL : SCH_HIGH;
    let power: string;
    if (c.powerMode) {
      targets.push({ id: "power.mode.ac", value: G(guid) });
      if (c.battery) targets.push({ id: "power.mode.dc", value: G(guid) });
      power = `Energiemodus „${modeOpts.find((o) => sameValue(o.value, G(guid)))!.label}“${m === "performance" && c.battery ? " (auch im Akkubetrieb)" : ""}`;
      if (!c.balancedActive) notes.push("Der Energiemodus wirkt laut Microsoft nur mit dem Energiesparplan „Ausgewogen“ – gerade ist ein anderer Plan aktiv.");
    } else if (schemeOpts.some((o) => sameValue(o.value, G(scheme)))) {
      targets.push({ id: "power.scheme", value: G(scheme) });
      power = `Energiesparplan „${schemeOpts.find((o) => sameValue(o.value, G(scheme)))!.label}“`;
      notes.push("Auf diesem System gibt es den Windows-Energiemodus nicht – stattdessen wird der Energiesparplan umgestellt.");
    } else {
      power = "Energie unverändert";
    }
    for (const id of m === "balanced" ? STANDARD : REDUCED) targets.push({ id, value: B(m === "balanced") });
    targets.push({ id: "visual.transparency", value: B(m === "balanced") });
    if (m === "performance" && c.battery) notes.push("Im Akkubetrieb verbraucht dieser Modus deutlich mehr Strom, der Akku ist schneller leer.");
    const summary =
      m === "saver"
        ? `Spart Strom: ${power}; Animationen, Schatten und Transparenz aus.`
        : m === "balanced"
          ? `Windows-Standard: ${power}; alle visuellen Effekte und Transparenz an.`
          : `Volle Leistung: ${power}; Animationen, Schatten und Transparenz aus.`;
    return { id: m, label: MODE_LABEL[m], summary, targets, notes };
  });
}

function detect(list: ModeInfo[], settings: SettingState[]): ModeId | null {
  const matches = list.filter((m) => {
    let compared = 0;
    for (const t of m.targets) {
      const s = settings.find((x) => x.id === t.id);
      if (!s || !(s.avail === "ok" || s.avail === "admin") || !s.effective) continue;
      compared++;
      if (!sameValue(s.effective, t.value)) return false;
    }
    return compared > 0;
  });
  return matches.length === 1 ? matches[0].id : null;
}

// --- Verlauf -----------------------------------------------------------------------------------

interface MockSnap extends SnapInfo {
  values: [string, PerfValue][];
  after: [string, PerfValue][] | null;
}
const history: MockSnap[] = [];
let hiddenForeign = 0;
if (scenario === "history" || scenario === "drift") {
  const base: [string, PerfValue][] = [...values];
  const t = now();
  history.push({ id: "m-3", at: t - 3600 * 5, label: "Modus Leistung angewendet", items: base.length, values: base, after: [["visual.transparency", B(false)], ["visual.dropshadow", B(true)]] });
  history.push({ id: "m-2", at: t - 86400 * 2, label: "2 Autostart-Einträge ausgeschaltet", items: base.length, values: base, after: null });
  history.push({ id: "m-1", at: t - 86400 * 9, label: "1 Einstellung geändert", items: base.length, values: base, after: null });
  hiddenForeign = 2;
  if (scenario === "history") history[0].after = null;
}

function drift(settings: SettingState[]): Drift[] {
  const after = history[0]?.after;
  if (!after) return [];
  const out: Drift[] = [];
  for (const [id, v] of after) {
    const s = settings.find((x) => x.id === id);
    if (s?.value && !sameValue(s.value, v)) out.push({ id, label: s.label, expected: valueLabel(s, v), now: valueLabel(s, s.value) });
  }
  return out;
}

export async function perfState(): Promise<PerfState> {
  await delay(180);
  const c = caps();
  const settings = allSettings();
  const m = modes(c);
  return {
    settings,
    startup: entries(),
    startupNotes: autostart === "broken" ? ["Startordner (alle Benutzer) liegt im Netz – Sys-Conf liest ihn nicht."] : [],
    caps: c,
    modes: m,
    currentMode: detect(m, settings),
    history: {
      entries: history.map(({ id, at, label, items }) => ({ id, at, label, items })),
      hiddenForeign,
      notice: null,
    },
    drift: drift(settings),
  };
}

// --- Planen und Anwenden ----------------------------------------------------------------------

let lastPlan: Plan | null = null;
let planSeq = 1;
let cancelled = false;

function text(s: SettingState, v: PerfValue | null): string {
  if (!v) return "nicht lesbar";
  if (v.k === "unset") return s.group === "startup" ? "eingeschaltet (kein Eintrag)" : "nicht gesetzt (Windows-Standard: an)";
  if (v.k === "raw") return rawEnabled(v) === null ? "Zustand unklar" : rawEnabled(v) ? "eingeschaltet" : "ausgeschaltet";
  return valueLabel(s, v);
}

export async function perfPlan(req: PlanRequest): Promise<Plan> {
  await delay(150);
  const settings = allSettings();
  const restore = req.restore ? history.find((h) => h.id === req.restore) : null;
  if (req.restore && !restore) throw "Diese Sicherung gibt es nicht (oder sie stammt von einem anderen PC).";
  const wishes: [string, PerfValue][] = restore ? restore.values : req.changes.map((c) => [c.id, c.value]);
  if (!wishes.length) throw "Es ist nichts vorgemerkt.";
  const steps: PlanStep[] = [];
  for (const [id, want] of wishes) {
    const s = settings.find((x) => x.id === id);
    if (!s) {
      if (!restore) throw `Unbekannte Einstellung: ${id}`;
      continue;
    }
    if (s.kind === "info") {
      if (!restore) throw `„${s.label}“: wird nur angezeigt und nie geändert.`;
      continue;
    }
    if (!restore && (want.k === "unset" || want.k === "raw")) throw `„${s.label}“: unerlaubter Wert.`;
    let to = want;
    if (s.group === "startup" && want.k === "bool") to = want.v ? (s.value?.k === "unset" ? UNSET : { k: "raw", v: ON_RAW }) : { k: "raw", v: OFF_RAW(now()) };
    const current = to.k === "unset" || to.k === "raw" ? s.value : s.effective;
    const step: PlanStep = { id, label: s.label, group: s.group, from: s.value, to, fromText: text(s, s.value), toText: text(s, to), action: "change", reason: "", notes: [], admin: s.admin, uiGroup: s.uiGroup };
    const startupSame = s.group === "startup" && want.k === "bool" && s.effective?.k === "bool" && s.effective.v === want.v;
    if (sameValue(current, to) || startupSame) step.action = "same";
    else if (s.avail !== "ok") {
      step.action = "skip";
      step.reason = s.avail === "admin" ? "Braucht Adminrechte." : s.why || "Gibt es auf diesem System nicht.";
    } else {
      if (s.relogin) step.notes.push("wirkt nach erneuter Anmeldung");
      if (to.k === "unset" && s.group !== "startup") step.notes.push("Wert wird gelöscht (Windows-Standard)");
      if (s.admin) step.notes.push("braucht Adminrechte");
    }
    steps.push(step);
  }
  const order = settings.map((s) => s.id);
  steps.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  const changes = steps.filter((s) => s.action === "change");
  let label: string;
  if (restore) label = `Wiederherstellen: ${restore.label} vom ${new Date(restore.at * 1000).toLocaleDateString("de-CH")}`;
  else if (req.mode) label = `Modus ${MODE_LABEL[req.mode]} angewendet`;
  else if (changes.length && changes.every((s) => s.group === "startup")) {
    const off = changes.filter((s) => s.to.k === "raw" && rawEnabled(s.to) === false).length;
    const w = changes.length === 1 ? "Autostart-Eintrag" : "Autostart-Einträge";
    label = off === changes.length ? `${changes.length} ${w} ausgeschaltet` : off === 0 ? `${changes.length} ${w} eingeschaltet` : `${changes.length} ${w} geändert`;
  } else label = `${changes.length} ${changes.length === 1 ? "Einstellung" : "Einstellungen"} geändert`;
  const notes: string[] = [];
  const c = caps();
  if (req.mode && !c.powerMode) notes.push("Auf diesem System gibt es den Windows-Energiemodus nicht – stattdessen wird der Energiesparplan umgestellt.");
  if (c.battery && changes.some((s) => s.id.startsWith("power.mode.") && sameValue(s.to, G(MODE_PERF)))) notes.push("Im Akkubetrieb verbraucht dieser Modus deutlich mehr Strom, der Akku ist schneller leer.");
  if (changes.some((s) => s.notes.includes("wirkt nach erneuter Anmeldung"))) notes.push("Manches wirkt erst nach erneuter Anmeldung. Sys-Conf meldet nie ab und startet den Explorer nicht neu.");
  const adminSkips = steps.filter((s) => s.action === "skip" && s.reason.includes("Adminrechte")).length;
  if (adminSkips) notes.push(`${adminSkips} ${adminSkips === 1 ? "Einstellung braucht" : "Einstellungen brauchen"} Adminrechte und ${adminSkips === 1 ? "wird" : "werden"} übersprungen.`);
  lastPlan = { id: planSeq++, label, restore: !!restore, steps, notes, changes: changes.length };
  return lastPlan;
}

export async function perfApply(planId: number): Promise<ApplyResult> {
  const plan = lastPlan;
  lastPlan = null;
  if (!plan || plan.id !== planId) throw "Die Vorschau ist veraltet – bitte „Anwenden …“ erneut öffnen.";
  cancelled = false;
  const rows: OutcomeRow[] = [];
  const row = (s: PlanStep, result: OutcomeRow["result"], reason = ""): OutcomeRow => ({
    id: s.id,
    label: s.label,
    group: s.group,
    result,
    reason,
    fromText: s.fromText,
    toText: s.toText,
    needsAdmin: reason.includes("Adminrechte"),
    relogin: result === "changed" && s.notes.includes("wirkt nach erneuter Anmeldung"),
    uiGroup: s.uiGroup,
  });
  let snapshotId = "";
  if (plan.changes > 0) {
    await delay(250);
    if (scenario === "fail") throw "Sicherung nicht möglich, nichts verändert. (Mock: Der Datenordner ist schreibgeschützt.)";
    snapshotId = `m-${Date.now()}`;
    history.unshift({ id: snapshotId, at: now(), label: plan.label, items: values.size, values: [...values], after: null });
    history.splice(10);
  }
  let done = 0;
  const after: [string, PerfValue][] = [];
  for (const s of plan.steps) {
    if (s.action === "same") rows.push(row(s, "same"));
    else if (s.action === "skip") rows.push(row(s, "skipped", s.reason));
    else {
      if (cancelled) {
        rows.push(row(s, "skipped", "Abgebrochen – nicht angewendet."));
        continue;
      }
      await delay(140);
      if (scenario === "partial" && (s.id === "power.faststart" || s.id.startsWith("startup:hklm"))) {
        rows.push(row(s, "failed", "Zugriff verweigert (Fehler 5). Vermutlich nur mit Adminrechten möglich."));
      } else if (scenario === "partial" && s.id === "visual.dropshadow") {
        rows.push(row(s, "failed", "Nicht angewendet: Der Wert ist danach nicht wie gewünscht (vermutlich Richtlinie oder Windows-Schutz)."));
      } else {
        values.set(s.id, s.to);
        after.push([s.id, s.to]);
        rows.push(row(s, "changed"));
      }
      done++;
      events.perfProgress.emit({ done, total: plan.changes });
    }
  }
  if (snapshotId) history[0].after = after;
  return {
    snapshotId,
    label: plan.label,
    rows,
    cancelled,
    changed: rows.filter((r) => r.result === "changed").length,
    failed: rows.filter((r) => r.result === "failed").length,
    needsAdmin: rows.some((r) => r.needsAdmin && r.result !== "changed"),
    relogin: rows.some((r) => r.relogin),
  };
}

export async function perfCancel(): Promise<void> {
  cancelled = true;
}

// --- Für den Einrichten-Mock: derselbe „Schreibweg“ (Snapshot im Verlauf, Werte im Speicher) ---

/** Plan nur für Einstellungen (wie perf::plan::plan_steps). */
export async function mockSettingsPlan(changes: { id: string; value: PerfValue }[]): Promise<PlanStep[]> {
  if (!changes.length) return [];
  const p = await perfPlan({ changes, mode: null, restore: null });
  lastPlan = null;
  return p.steps;
}

/** Snapshot + Schreiben. `fail` = Snapshot nicht schreibbar (dann nichts geändert). */
export function mockWriteSettings(steps: PlanStep[], label: string, fail: boolean): { snapshotId: string; rows: OutcomeRow[]; error: string | null } {
  const changes = steps.filter((s) => s.action === "change");
  const row = (s: PlanStep, result: OutcomeRow["result"], reason = ""): OutcomeRow => ({
    id: s.id,
    label: s.label,
    group: s.group,
    result,
    reason,
    fromText: s.fromText,
    toText: s.toText,
    needsAdmin: reason.includes("Adminrechte"),
    relogin: false,
    uiGroup: s.uiGroup,
  });
  if (!changes.length) return { snapshotId: "", rows: steps.map((s) => row(s, s.action === "same" ? "same" : "skipped", s.reason)), error: null };
  if (fail) return { snapshotId: "", rows: [], error: "Mock: Der Datenordner ist schreibgeschützt." };
  const snapshotId = `m-${Date.now()}`;
  history.unshift({ id: snapshotId, at: now(), label, items: values.size, values: [...values], after: null });
  history.splice(10);
  const rows = steps.map((s) => {
    if (s.action !== "change") return row(s, s.action === "same" ? "same" : "skipped", s.reason);
    values.set(s.id, s.to);
    return row(s, "changed");
  });
  return { snapshotId, rows, error: null };
}
