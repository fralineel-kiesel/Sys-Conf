// Mock für das Modul Einrichten (nur im Browser, `npm run dev`). Es wird NICHTS ausgeführt –
// ein Speicher im Frontend wird verändert, damit man Vormerken, Sheet, Ergebnis, Protokoll und
// Presets ohne Risiko ansehen kann.
//
//   ?setup=win11 (Standard) | win10 | nowinget | nostore | partial | fail | denied | policy | reboot | slow
//     nowinget  winget fehlt                       nostore  PackageManager nicht verfügbar
//     partial   Anwenden mit Teilerfolg            fail     Snapshot nicht schreibbar
//     denied    Entfernen abgelehnt (Windows)      policy   Zeilen durch Richtlinie gesperrt
//     reboot    Installation braucht Neustart      slow     lange Installation (Anhalten testen)
//     hash      Chrome scheitert an der Prüfsumme (0x8A150011, Etappe 7; auch bei partial)
//   ?admin=1&account=other: erhöht mit dem Konto eines anderen Administrators (Hinweis „pro Benutzer“)
//   ?updates=none|some|many|error|long (Standard some) · ?preset=ok|bad|new|big (Import)
//   ?admin=1 · ?win=10 wirken wie bisher.
import { events } from "./events";
import { mockSettingsPlan, mockWriteSettings } from "./mock-perf";
import type { PlanStep } from "./perftypes";
import { validProgramId } from "./setuputil";
import type {
  Ack,
  AppRow,
  ImportResult,
  LinkInfo,
  LinkOpened,
  LogView,
  Preset,
  PresetInfo,
  PresetSelection,
  ProgramInfo,
  RowResult,
  SetupPlan,
  SetupRequest,
  SetupResult,
  SetupRow,
  SetupState,
  SetupStep,
  UpdateItem,
  UpdateResult,
} from "./setuptypes";

const params = new URLSearchParams(location.search);
const scenario = params.get("setup") ?? "win11";
const win10 = scenario === "win10" || params.get("win") === "10";
const admin = params.get("admin") === "1";
/** ?account=other: Sys-Conf läuft mit dem Passwort eines anderen Administrators (nur mit ?admin=1) */
const otherAccount = params.get("account") === "other";
const ACCOUNTS = { user: otherAccount ? "MUSTER-PC\\admin" : "MUSTER-PC\\benutzer", sessionUser: "MUSTER-PC\\benutzer" as string | null };
const updatesMode = params.get("updates") ?? "some";
const presetMode = params.get("preset") ?? "ok";
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));
const now = () => Math.floor(Date.now() / 1000);

/** Spiegel der festen Liste (setup/appx.rs) – Test prüft, dass die IDs gleich sind. */
export const MOCK_APPS: (Omit<AppRow, "version" | "locked"> & { installed: boolean })[] = [
  { id: "solitaire", label: "Microsoft Solitaire Collection", publisher: "Microsoft", summary: "Kartenspiele mit Werbung.", win: "both", category: "games", recommended: true, note: null, installed: true },
  { id: "xbox", label: "Xbox-App", publisher: "Microsoft", summary: "Spiele-Store und Xbox-Konto.", win: "both", category: "games", recommended: false, note: "Kann die Anmeldung in Spielen betreffen.", installed: true },
  { id: "xbox_gamebar", label: "Xbox Game Bar", publisher: "Microsoft", summary: "Einblendung für Aufnahmen und Chats in Spielen.", win: "both", category: "games", recommended: false, note: "Kann die Anmeldung in Spielen betreffen.", installed: true },
  { id: "movies_tv", label: "Filme & TV", publisher: "Microsoft", summary: "Videos abspielen und Filme kaufen.", win: "both", category: "games", recommended: false, note: null, installed: win10 },
  { id: "bing_news", label: "Microsoft News", publisher: "Microsoft", summary: "Nachrichten von MSN.", win: "both", category: "services", recommended: true, note: null, installed: true },
  { id: "bing_weather", label: "Microsoft Wetter", publisher: "Microsoft", summary: "Wetter von MSN.", win: "both", category: "services", recommended: true, note: null, installed: true },
  { id: "tips", label: "Tipps", publisher: "Microsoft", summary: "Einführung und Tipps zu Windows.", win: "both", category: "services", recommended: true, note: null, installed: true },
  { id: "feedback_hub", label: "Feedback-Hub", publisher: "Microsoft", summary: "Rückmeldungen an Microsoft senden.", win: "both", category: "services", recommended: true, note: null, installed: true },
  { id: "copilot", label: "Microsoft Copilot", publisher: "Microsoft", summary: "KI-Assistent von Microsoft.", win: "w11", category: "services", recommended: false, note: "Windows lehnt das Entfernen je nach Version ab – Sys-Conf sagt es dann ehrlich.", installed: !win10 },
  { id: "maps", label: "Karten", publisher: "Microsoft", summary: "Karten und Routen.", win: "both", category: "services", recommended: false, note: null, installed: win10 },
  { id: "cortana", label: "Cortana (App)", publisher: "Microsoft", summary: "Sprachassistent (die Suche bleibt).", win: "w10", category: "services", recommended: false, note: null, installed: win10 },
  { id: "mixed_reality", label: "Mixed Reality-Portal", publisher: "Microsoft", summary: "Einrichtung von VR-Brillen.", win: "w10", category: "other", recommended: false, note: null, installed: win10 },
  { id: "viewer_3d", label: "3D-Viewer", publisher: "Microsoft", summary: "3D-Modelle ansehen.", win: "w10", category: "other", recommended: false, note: null, installed: win10 },
  { id: "clipchamp", label: "Clipchamp", publisher: "Microsoft", summary: "Videobearbeitung (Online-Konto nötig).", win: "w11", category: "office", recommended: true, note: null, installed: !win10 },
  { id: "teams_personal", label: "Microsoft Teams (privat)", publisher: "Microsoft", summary: "Teams für private Konten (das alte „Chat“ von Windows 11).", win: "w11", category: "office", recommended: true, note: "Nur das private Teams – das Teams für Arbeit oder Schule bleibt.", installed: !win10 },
  { id: "office_hub", label: "Microsoft 365 (Office)", publisher: "Microsoft", summary: "Startseite für Office-Apps; installiertes Office bleibt.", win: "both", category: "office", recommended: false, note: null, installed: true },
  { id: "todo", label: "Microsoft To Do", publisher: "Microsoft", summary: "Aufgabenlisten mit Microsoft-Konto.", win: "both", category: "office", recommended: false, note: null, installed: true },
  { id: "phone_link", label: "Smartphone-Link", publisher: "Microsoft", summary: "Handy mit dem PC verbinden.", win: "both", category: "office", recommended: false, note: null, installed: true },
  { id: "power_automate", label: "Power Automate", publisher: "Microsoft", summary: "Abläufe am PC automatisieren.", win: "w11", category: "office", recommended: true, note: null, installed: !win10 },
  { id: "skype", label: "Skype", publisher: "Microsoft", summary: "Videotelefonie (eingestellt).", win: "w10", category: "office", recommended: false, note: null, installed: win10 },
  { id: "quick_assist", label: "Remotehilfe (Quick Assist)", publisher: "Microsoft", summary: "Fernhilfe über das Internet.", win: "both", category: "other", recommended: false, note: "Wird von manchen Supportstellen für Fernhilfe genutzt.", installed: true },
];

/** Spiegel der kuratierten Liste (setup/winget.rs) – Test prüft, dass die IDs gleich sind. */
/** Alte IDs → Eintrag der Liste (wie winget::ALIASES) */
export const MOCK_ALIASES: Record<string, string> = { "mozilla.firefox": "Mozilla.Firefox.de" };
const curatedProgram = (id: string): ProgramInfo | undefined => {
  const want = (MOCK_ALIASES[id.toLowerCase()] ?? id).toLowerCase();
  return MOCK_PROGRAMS.find((p) => p.id.toLowerCase() === want);
};
export const MOCK_PROGRAMS: ProgramInfo[] = [
  { id: "Google.Chrome", name: "Google Chrome", publisher: "Google LLC", summary: "Webbrowser von Google.", group: "browser", link: "vendor-chrome", scope: "machine" },
  { id: "Mozilla.Firefox.de", name: "Mozilla Firefox (Deutsch)", publisher: "Mozilla", summary: "Freier Webbrowser, deutsche Ausgabe.", group: "browser", link: "vendor-firefox", scope: "machine" },
  { id: "MullvadVPN.MullvadBrowser", name: "Mullvad Browser", publisher: "Mullvad VPN", summary: "Browser mit starkem Schutz der Privatsphäre (auf Basis von Tor Browser).", note: "Wird nur für das aktuelle Konto installiert", group: "browser", link: "vendor-mullvad", scope: "user" },
  { id: "ImputNet.Helium", name: "Helium", publisher: "The Helium Authors", summary: "Schlanker Browser auf Basis von Chromium, ohne Werbung und Telemetrie.", note: "Junges Projekt (Version 0.x)", group: "browser", link: "vendor-helium", scope: "user" },
  { id: "Vivaldi.Vivaldi", name: "Vivaldi", publisher: "Vivaldi Technologies AS.", summary: "Browser mit vielen Einstellungen, auf Basis von Chromium.", group: "browser", link: "vendor-vivaldi", scope: "user" },
  { id: "Brave.Brave", name: "Brave", publisher: "Brave Software Inc", summary: "Browser mit eingebautem Werbe- und Tracker-Blocker.", group: "browser", link: "vendor-brave", scope: "user" },
  { id: "DuckDuckGo.DesktopBrowser", name: "DuckDuckGo", publisher: "DuckDuckGo", summary: "Browser mit Tracker-Schutz von DuckDuckGo.", group: "browser", link: "vendor-duckduckgo", scope: "user" },
  { id: "7zip.7zip", name: "7-Zip", publisher: "Igor Pavlov", summary: "Packprogramm (ZIP, 7z, RAR entpacken).", group: "other", link: null, scope: "machine" },
  { id: "VideoLAN.VLC", name: "VLC media player", publisher: "VideoLAN", summary: "Spielt fast alle Video- und Audioformate.", group: "other", link: null, scope: "machine" },
  { id: "Mozilla.Thunderbird", name: "Mozilla Thunderbird", publisher: "Mozilla", summary: "E-Mail-Programm.", group: "other", link: null, scope: "machine" },
  { id: "Notepad++.Notepad++", name: "Notepad++", publisher: "Notepad++ Team", summary: "Texteditor für Konfigurationsdateien und Skripte.", group: "other", link: null, scope: "machine" },
  { id: "Adobe.Acrobat.Reader.64-bit", name: "Adobe Acrobat Reader (64-bit)", publisher: "Adobe", summary: "PDF-Dateien lesen und ausfüllen.", group: "other", link: null, scope: "machine" },
  { id: "TheDocumentFoundation.LibreOffice", name: "LibreOffice", publisher: "The Document Foundation", summary: "Freie Büro-Programme (Text, Tabellen, Präsentationen).", group: "other", link: null, scope: "machine" },
  { id: "Microsoft.PowerToys", name: "PowerToys", publisher: "Microsoft Corporation", summary: "Zusatzwerkzeuge für Windows.", group: "other", link: null, scope: "machine" },
  { id: "Microsoft.WindowsTerminal", name: "Windows Terminal", publisher: "Microsoft Corporation", summary: "Moderne Konsole mit Tabs.", group: "other", link: null, scope: "machine" },
  { id: "WinDirStat.WinDirStat", name: "WinDirStat", publisher: "The WinDirStat Team", summary: "Zeigt, was den Speicherplatz belegt.", group: "other", link: null, scope: "machine" },
  { id: "REALiX.HWiNFO", name: "HWiNFO", publisher: "Martin Malik, REALiX s.r.o.", summary: "Detaillierte Hardware-Infos und Sensoren.", group: "other", link: null, scope: "machine" },
  { id: "AntibodySoftware.WizTree", name: "WizTree", publisher: "Antibody Software", summary: "Zeigt sehr schnell, was den Speicherplatz belegt.", note: "Nur privat gratis. In Firmen braucht es eine Lizenz (Supporter-Code) pro Standort.", group: "other", link: null, scope: "machine" },
  { id: "voidtools.Everything", name: "Everything", publisher: "voidtools", summary: "Findet Dateien nach Namen in Sekunden.", group: "other", link: null, scope: "machine" },
  { id: "Apple.iTunes", name: "iTunes", publisher: "Apple Inc.", summary: "Musik, Podcasts und Hörbücher von Apple.", note: "Apple empfiehlt Apple Music, Apple TV und Apple-Geräte aus dem Store. iTunes für Podcasts und Hörbücher.", group: "other", link: null, scope: "machine" },
];

const installed = new Set(MOCK_APPS.filter((a) => a.installed).map((a) => a.id));
const installedPrograms = new Set<string>(["7zip.7zip"]);
const log: LogView[] = [];
const hiddenForeign = 3;
let presets: (PresetInfo & { content: Preset })[] = [];

const BUILTIN: Preset = {
  name: "Frischer Laptop (Vorschlag)",
  description: "Vorschlag von Sys-Conf: Datenschutz-Schalter aus, Dateiendungen sichtbar, unkritische Apps entfernen. Keine Programme.",
  settings: [
    { id: "privacy.advertising_id", value: { k: "bool", v: false } },
    { id: "privacy.tailored", value: { k: "bool", v: false } },
    { id: "privacy.inking", value: { k: "bool", v: false } },
    { id: "privacy.language_list", value: { k: "bool", v: false } },
    { id: "explorer.file_ext", value: { k: "bool", v: true } },
  ],
  apps: ["solitaire", "bing_news", "bing_weather", "tips", "clipchamp", "teams_personal", "feedback_hub", "power_automate"],
  programs: [],
  skipped: [],
};

function info(file: string, p: Preset, builtin: boolean): PresetInfo {
  return { file, name: p.name, description: p.description, builtin, settings: p.settings.length, apps: p.apps.length, programs: p.programs.length, error: null };
}

export async function setupState(): Promise<SetupState> {
  await delay(160);
  const rows: AppRow[] = MOCK_APPS.filter((a) => installed.has(a.id)).map(({ installed: _i, ...a }) => ({ ...a, version: "1.0.0.0", locked: null }));
  return {
    apps: scenario === "nostore" ? { available: false, reason: "Paketverwaltung von Windows nicht verfügbar (Mock: Klasse nicht registriert).", rows: [] } : { available: true, reason: "", rows },
    winget:
      scenario === "nowinget"
        ? { available: false, version: null, reason: "winget ist auf diesem Konto nicht verfügbar. winget gehört zum „App Installer“ aus dem Microsoft Store. Es fehlt z. B. unter Windows 10 ohne App Installer, in der Windows-Sandbox oder in einem Konto, das noch nie angemeldet war. Läuft Sys-Conf unter einem anderen Administratorkonto (Passwort statt Bestätigung), gilt das winget dieses Kontos. Sys-Conf installiert den App Installer nicht selbst." }
        : { available: true, version: "1.26.430.0", reason: "" },
    programs: MOCK_PROGRAMS,
    admin,
    otherAccount: admin ? otherAccount : false,
    accounts: admin && otherAccount ? ACCOUNTS : { user: ACCOUNTS.sessionUser!, sessionUser: ACCOUNTS.sessionUser },
    win11: !win10,
    build: win10 ? 19045 : 26100,
    keyboard: { language: "Deutsch (Schweiz)", layout: "Swiss German", id: "00000807" },
    log: { entries: [...log].reverse(), hiddenForeign, notice: null },
    presets: [info("builtin:fresh", BUILTIN, true), ...presets.map(({ content: _c, ...p }) => p)],
    rebootPending: scenario === "reboot",
  };
}

let lastPlan: (SetupPlan & { perfSteps: PlanStep[] }) | null = null;
let planSeq = 1;
let cancelled = false;

export async function setupPlan(req: SetupRequest): Promise<SetupPlan> {
  await delay(150);
  if (!req.settings.length && !req.apps.length && !req.programs.length) throw "Es ist nichts vorgemerkt.";
  const perfSteps = await mockSettingsPlan(req.settings);
  const steps: SetupStep[] = perfSteps.map((s) => ({
    kind: "einstellung",
    id: s.id,
    label: s.label,
    publisher: "",
    fromText: s.fromText,
    toText: s.toText,
    action: s.action,
    reason: s.reason,
    notes: s.action === "change" && s.id.startsWith("explorer.") ? [...s.notes, "wirkt im nächsten Explorer-Fenster (sonst nach erneuter Anmeldung)"] : s.action === "change" && (s.id.startsWith("taskbar.") || s.id.startsWith("start.")) ? [...s.notes, "wirkt eventuell erst nach erneuter Anmeldung"] : s.notes,
    custom: false,
    uiGroup: s.uiGroup,
  }));
  for (const a of MOCK_APPS.filter((x) => req.apps.includes(x.id))) {
    const st: SetupStep = { kind: "appEntfernen", id: a.id, label: a.label, publisher: a.publisher, fromText: "", toText: "", action: "change", reason: "", notes: a.note ? [a.note] : [], custom: false, uiGroup: null };
    if (scenario === "nostore") Object.assign(st, { action: "skip", reason: "Auf diesem System nicht verfügbar: Paketverwaltung von Windows nicht verfügbar." });
    else if (!installed.has(a.id)) Object.assign(st, { action: "same", reason: "Ist nicht (mehr) installiert." });
    else if (req.allUsers && !admin) Object.assign(st, { action: "skip", reason: "Für alle Konten nur mit Adminrechten möglich." });
    steps.push(st);
  }
  if (req.apps.some((id) => !MOCK_APPS.some((a) => a.id === id))) throw "Unbekannte App.";
  for (const w of req.programs) {
    const c = curatedProgram(w.id);
    const notes = c?.note ? [c.note] : [];
    if (c?.scope === "user" && admin) notes.push(otherAccount ? `Sys-Conf läuft unter dem Konto „${ACCOUNTS.user}“, angemeldet ist „${ACCOUNTS.sessionUser}“: Dieses Programm wird für „${ACCOUNTS.user}“ installiert, nicht für „${ACCOUNTS.sessionUser}“.` : "");
    const st: SetupStep = { kind: "programmInstallieren", id: c?.id ?? w.id, label: c?.name ?? w.id, publisher: c?.publisher ?? "", fromText: "", toText: "", action: "change", reason: "", notes: notes.filter(Boolean), custom: false, uiGroup: null };
    if (!c && !w.fromPreset) throw `„${w.id}“ steht nicht in der Liste der Programme.`;
    if (!c && validProgramId(w.id)) Object.assign(st, { custom: true, publisher: "aus dem Preset, nicht von Sys-Conf geprüft" });
    else if (!c) Object.assign(st, { action: "skip", reason: "Ungültige Paket-ID – wird nie ausgeführt." });
    if (st.action === "change" && scenario === "nowinget") Object.assign(st, { action: "skip", reason: "winget ist auf diesem Konto nicht verfügbar." });
    steps.push(st);
  }
  const notes: string[] = [];
  if (steps.some((s) => s.kind === "appEntfernen" && s.action === "change")) {
    notes.push(req.allUsers ? "Für alle Konten: Die Apps werden für alle Benutzer entfernt, und neue Konten bekommen sie nicht mehr." : "Nur für dein Konto: Andere Benutzer auf diesem PC behalten die Apps.");
    if (req.allUsers) notes.push("Grosse Windows-Updates (Funktionsupdates) können einzelne Apps wieder bereitstellen.");
  }
  if (steps.some((s) => s.custom && s.action === "change")) notes.push("Mindestens ein Programm stammt aus dem Preset und steht nicht in der Liste von Sys-Conf – bitte prüfen, ob du ihm vertraust.");
  if (steps.some((s) => s.kind === "einstellung" && s.action === "change" && s.notes.some((n) => n.includes("Anmeldung")))) notes.push("Manches wirkt erst nach erneuter Anmeldung. Sys-Conf meldet nie ab und startet den Explorer nicht neu.");
  const count = (k: SetupStep["kind"]) => steps.filter((s) => s.kind === k && s.action === "change").length;
  lastPlan = { id: planSeq++, steps, notes, allUsers: req.allUsers, admin, settingsCount: count("einstellung"), appsCount: count("appEntfernen"), programsCount: count("programmInstallieren"), perfSteps };
  const { perfSteps: _p, ...plan } = lastPlan;
  return plan;
}

function addLog(r: SetupRow): void {
  log.push({ at: now(), kind: r.kind, label: r.label, id: r.id, result: r.result, reason: r.reason });
  if (log.length > 200) log.splice(0, log.length - 200);
}

export async function setupApply(planId: number, ack: Ack): Promise<SetupResult> {
  const plan = lastPlan;
  lastPlan = null;
  if (!plan || plan.id !== planId) throw "Die Vorschau ist veraltet – bitte „Anwenden …“ erneut öffnen.";
  cancelled = false;
  const rows: SetupRow[] = [];
  const row = (s: SetupStep, result: RowResult, reason = "", output = ""): SetupRow => ({ kind: s.kind, id: s.id, label: s.label, result, reason, fromText: s.fromText, toText: s.toText, output, needsAdmin: reason.includes("Adminrechte"), uiGroup: s.uiGroup });
  let snapshotId = "";
  let snapshotError: string | null = null;
  // 1. Snapshot + Einstellungen
  if (plan.settingsCount) {
    events.setupProgress.emit({ group: 1, done: 0, total: plan.settingsCount, label: "Sicherung wird angelegt …" });
    await delay(300);
    const w = mockWriteSettings(plan.perfSteps, `Einrichten: ${plan.settingsCount} ${plan.settingsCount === 1 ? "Einstellung" : "Einstellungen"} geändert`, scenario === "fail");
    if (w.error) {
      snapshotError = w.error;
      for (const s of plan.steps.filter((x) => x.kind === "einstellung")) rows.push(row(s, "skipped", s.action === "change" ? `Sicherung nicht möglich – keine Einstellung geändert (${w.error}).` : s.reason));
    } else {
      snapshotId = w.snapshotId;
      for (const r of w.rows) {
        const res: RowResult = r.result === "changed" ? "done" : r.result === "same" ? "alreadyDone" : r.result === "failed" ? "failed" : "skipped";
        const sr: SetupRow = { kind: "einstellung", id: r.id, label: r.label, result: res, reason: r.reason, fromText: r.fromText, toText: r.toText, output: "", needsAdmin: r.needsAdmin, uiGroup: r.uiGroup };
        if (res !== "alreadyDone") addLog(sr);
        rows.push(sr);
      }
    }
  } else for (const s of plan.steps.filter((x) => x.kind === "einstellung")) rows.push(row(s, s.action === "same" ? "alreadyDone" : "skipped", s.reason));
  // 2. Apps, 3. Programme
  for (const [group, kind] of [[2, "appEntfernen"], [3, "programmInstallieren"]] as const) {
    const steps = plan.steps.filter((s) => s.kind === kind);
    const total = steps.filter((s) => s.action === "change").length;
    const confirmed = kind === "appEntfernen" ? ack.apps : ack.programs && ack.licenses;
    let done = 0;
    for (const s of steps) {
      if (s.action === "same") rows.push(row(s, "alreadyDone", s.reason));
      else if (s.action === "skip") rows.push(row(s, "skipped", s.reason));
      else if (!confirmed) rows.push(row(s, "skipped", "Nicht bestätigt – nicht ausgeführt."));
      else if (cancelled) {
        const r = row(s, "skipped", "Angehalten – nicht ausgeführt.");
        addLog(r);
        rows.push(r);
      } else {
        events.setupProgress.emit({ group, done, total, label: s.label });
        await delay(kind === "programmInstallieren" ? (scenario === "slow" ? 4000 : 900) : 350);
        let r: SetupRow;
        if (kind === "appEntfernen") {
          if (scenario === "denied" || s.id === "copilot") r = row(s, "failed", "Windows hat das Entfernen abgelehnt. Manche Apps gehören fest zu Windows und lassen sich nicht entfernen.");
          else if (scenario === "partial" && s.id === "xbox") r = row(s, "failed", "Die App wird gerade benutzt. Bitte schliessen und erneut versuchen.");
          else {
            installed.delete(s.id);
            r = row(s, "done");
          }
        } else if (s.custom && scenario !== "partial") {
          r = row(s, "failed", "Paket nicht gefunden (in der Quelle „winget“).", "Es wurde kein Paket gefunden, das den Eingabekriterien entspricht.");
        } else if ((scenario === "hash" || scenario === "partial") && s.id === "Google.Chrome") {
          r = row(s, "failed", "Die Datei beim Hersteller passt nicht zur Prüfsumme in winget, meist weil gerade eine neue Version erschienen ist. Nicht installiert. Später erneut versuchen oder von der Herstellerseite laden.", "Der Installer-Hash stimmt nicht überein.\nInstallation fehlgeschlagen mit Exitcode: 0x8a150011");
        } else if (installedPrograms.has(s.id)) {
          r = row(s, "alreadyDone", "Schon installiert – keine Aktualisierung nötig.", "Ein vorhandenes Paket wurde bereits installiert.\nEs wurde kein verfügbares Upgrade gefunden.");
        } else if (scenario === "partial" && s.id === "VideoLAN.VLC") {
          r = row(s, "failed", "Keine Internetverbindung. Bitte verbinden und erneut versuchen.", "Fehler beim Herunterladen des Installers.\nInstallation fehlgeschlagen mit Exitcode: 0x8a150107");
        } else if (scenario === "reboot") {
          installedPrograms.add(s.id);
          r = row(s, "rebootNeeded", "Installiert – zum Abschluss ist ein Neustart nötig. Sys-Conf startet nicht neu.", "Erfolgreich installiert. Starten Sie Ihren PC neu, um die Installation abzuschliessen.");
        } else {
          installedPrograms.add(s.id);
          r = row(s, "done", "Installiert.", `Gefunden ${s.label} [${s.id}] Version 1.0\nDiese Anwendung wird von ihrem Besitzer an Sie lizenziert.\nDas Installationsprogramm wird gestartet …\nErfolgreich installiert`);
        }
        addLog(r);
        rows.push(r);
        done++;
        events.setupProgress.emit({ group, done, total, label: s.label });
      }
    }
  }
  return {
    snapshotId,
    snapshotError,
    rows,
    cancelled,
    done: rows.filter((r) => r.result === "done" || r.result === "rebootNeeded").length,
    failed: rows.filter((r) => r.result === "failed").length,
    reboot: rows.some((r) => r.result === "rebootNeeded"),
    logError: null,
  };
}

export async function setupCancel(): Promise<void> {
  cancelled = true;
}

// --- Updates ---------------------------------------------------------------------------------

let searchCancel = false;
const SOME: UpdateItem[] = [
  { title: "2026-12 Kumulatives Update für Windows 11 Version 25H2 für x64-basierte Systeme (KB5071234)", kb: "KB5071234", category: "security", size: 912_000_000, reboot: true },
  { title: "Security Intelligence-Update für Microsoft Defender Antivirus – KB2267602 (Version 1.441.12.0)", kb: "KB2267602", category: "other", size: 64_500_000, reboot: false },
  { title: "Intel Corporation - Display - 32.0.101.6874", kb: null, category: "driver", size: 478_000_000, reboot: true },
  { title: "2026-12 Kumulatives Update für .NET Framework 3.5 und 4.8.1 (KB5071999)", kb: "KB5071999", category: "quality", size: null, reboot: false },
];

export async function setupUpdatesSearch(): Promise<UpdateResult> {
  searchCancel = false;
  const ms = updatesMode === "long" ? 40_000 : updatesMode === "many" ? 4000 : 2500;
  const start = Date.now();
  while (Date.now() - start < ms) {
    if (searchCancel) return { updates: [], cancelled: true, rebootPending: scenario === "reboot" };
    await delay(200);
  }
  if (updatesMode === "error") throw "Keine Verbindung zum Update-Server (0x8024402C). Internet prüfen.";
  const list = updatesMode === "none" ? [] : updatesMode === "many" ? Array.from({ length: 23 }, (_, i) => ({ ...SOME[i % SOME.length], title: `${SOME[i % SOME.length].title} #${i + 1}` })) : SOME;
  return { updates: list, cancelled: false, rebootPending: scenario === "reboot" };
}

export async function setupUpdatesCancel(): Promise<void> {
  searchCancel = true;
}

// --- Presets ---------------------------------------------------------------------------------

export async function setupPresetLoad(file: string): Promise<Preset> {
  await delay(80);
  if (file === "builtin:fresh") return BUILTIN;
  const p = presets.find((x) => x.file === file);
  if (!p) throw "Unbekanntes Preset.";
  return p.content;
}

export async function setupPresetImport(): Promise<ImportResult | null> {
  await delay(300);
  if (presetMode === "bad") throw "Die Datei ist kein gültiges Preset: JSON fehlerhaft (Zeile 3).";
  if (presetMode === "new") throw "Dieses Preset stammt von einer neueren Sys-Conf-Version (Format 2) – bitte Sys-Conf aktualisieren.";
  if (presetMode === "big") throw "Die Datei ist zu gross (höchstens 256 KB) – nicht geladen.";
  const content: Preset = {
    name: "Büro-Laptop Muster AG",
    description: "Von der IT: Datenschutz aus, Taskleiste links, Programme fürs Büro.",
    settings: [
      { id: "privacy.advertising_id", value: { k: "bool", v: false } },
      { id: "taskbar.align_left", value: { k: "bool", v: true } },
      { id: "explorer.file_ext", value: { k: "bool", v: true } },
    ],
    apps: ["solitaire", "xbox", "bing_news"],
    programs: [
      { id: "7zip.7zip", curated: true },
      { id: "Adobe.Acrobat.Reader.64-bit", curated: true },
      { id: "MusterAG.Zeiterfassung", curated: false },
    ],
    skipped: [
      { what: "Feld", value: "befehl", reason: "unbekanntes Feld – ignoriert" },
      { what: "Programm", value: "cmd /c calc", reason: "ungültige Paket-ID, wird nie ausgeführt" },
    ],
  };
  let file = "Büro-Laptop Muster AG.sysconf-preset.json";
  for (let i = 2; presets.some((p) => p.file === file); i++) file = `Büro-Laptop Muster AG ${i}.sysconf-preset.json`;
  const p = { ...info(file, content, false), content };
  presets.push(p);
  return { preset: info(file, content, false), skipped: content.skipped.length };
}

export async function setupPresetSave(name: string, description: string, selection: PresetSelection, overwrite: boolean): Promise<PresetInfo> {
  await delay(120);
  if (!name.trim()) throw "Bitte einen Namen eingeben.";
  const clean = name.replace(/[^\p{L}\p{N} ._-]/gu, " ").replace(/\s+/g, " ").trim().slice(0, 60) || "Preset";
  const file = `${clean}.sysconf-preset.json`;
  if (presets.some((p) => p.file === file) && !overwrite) throw `EXISTS:${file}`;
  const content: Preset = { name: name.trim(), description, settings: selection.settings, apps: selection.apps, programs: selection.programs.map((id) => ({ id, curated: !!curatedProgram(id) })), skipped: [] };
  presets = presets.filter((p) => p.file !== file);
  const p = { ...info(file, content, false), content };
  presets.push(p);
  return info(file, content, false);
}

// ---- Link-Liste (Spiegel von links.rs, nur Anzeige; Test vergleicht die IDs) ----------------
const MOCK_LINKS: LinkInfo[] = [
  { id: "sophos-central", url: "https://central.sophos.com" },
  { id: "starface-app", url: "https://starface.com/produktwelt/desktop-mobile-app/" },
  { id: "starface-versions", url: "https://knowledge.starface.de/pages/viewpage.action?pageId=46564694" },
  { id: "pcmanager-store", url: "ms-windows-store://pdp/?ProductId=9PM860492SZD" },
  { id: "vendor-chrome", url: "https://www.google.com/chrome/" },
  { id: "vendor-firefox", url: "https://www.firefox.com/de/" },
  { id: "vendor-mullvad", url: "https://mullvad.net/de/browser" },
  { id: "vendor-helium", url: "https://helium.computer/" },
  { id: "vendor-vivaldi", url: "https://vivaldi.com/de/" },
  { id: "vendor-brave", url: "https://brave.com/de/" },
  { id: "vendor-duckduckgo", url: "https://duckduckgo.com/windows" },
];
export async function linksList(): Promise<LinkInfo[]> {
  return MOCK_LINKS;
}
/** Mock: öffnet nichts. ?admin=1&links=fail = Öffnen über den Explorer klappt nicht → Adresse kopieren. */
export async function linkOpen(id: string): Promise<LinkOpened> {
  const l = MOCK_LINKS.find((x) => x.id === id);
  if (!l) throw "Unbekanntes Ziel.";
  const elevated = new URLSearchParams(location.search).get("admin") === "1";
  if (elevated && new URLSearchParams(location.search).get("links") === "fail")
    return { opened: false, elevated, url: l.url, message: "Nicht geöffnet – Sys-Conf öffnet keinen Browser mit Adminrechten (Desktop nicht gefunden). Adresse kopieren und selbst öffnen." };
  return { opened: true, elevated, url: l.url, message: "" };
}
