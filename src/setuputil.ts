// Modul „Einrichten“: reine Logik (von Node getestet: scripts/setup.test.ts).
// Vormerken (Einstellungen, Apps, Programme), Preset übernehmen, Texte, Sperren der Gruppen im Sheet,
// Updates-Anzeige, Protokoll und Bericht-Abschnitt „Einrichtung“.
//
// Die Wahrheit liegt im Backend: Whitelist, feste Apps-Liste, Negativliste, kuratierte Programme,
// ID-Regel, Planer und Ablauf (src-tauri/src/setup/). Hier wird nur vorgemerkt – ausgeführt wird
// ausschliesslich über Plan → Sheet → Anwenden.
import { fmtBytes, fmtDateTime, fmtNumber } from "./format.ts";
import { pendingCount, rowsOf, sameValue, setPending, valueLabel, type Pending } from "./perfutil.ts";
import type { SettingState } from "./perftypes.ts";
import type { ReportSection } from "./report.ts";
import type {
  Ack,
  AppCategory,
  AppRow,
  AppWin,
  LogInfo,
  Preset,
  PresetSelection,
  RowResult,
  SetupPlan,
  SetupRequest,
  SetupResult,
  SetupState,
  LogKind,
  StepKind,
  UpdateCategory,
  UpdateItem,
} from "./setuptypes.ts";

export const SETUP_HINT = "Nichts passiert, bis du auf Anwenden klickst.";

/** Kopfsätze der drei Gruppen im Sheet (wörtlich aus dem Auftrag). */
export const GROUP_HEAD: Record<StepKind, { title: string; text: string }> = {
  einstellung: { title: "Einstellungen", text: "Lassen sich mit Rückgängig zurücknehmen." },
  appEntfernen: { title: "Apps entfernen", text: "Nicht rückgängig über Sys-Conf. Entfernte Apps kannst du im Microsoft Store wieder installieren." },
  programmInstallieren: { title: "Programme installieren", text: "Braucht Internet. Lädt über winget von den Herstellern. Nicht rückgängig über Sys-Conf." },
};
export const ACK_TEXT = "Ich weiss, dass dies nicht über Sys-Conf rückgängig gemacht wird";
export const LICENSE_TEXT = "Ich akzeptiere die Lizenzbedingungen der aufgelisteten Programme und der winget-Quelle";
export const ALL_USERS_TEXT = "Für alle Konten und neue Konten verhindern";
export const OWN_ACCOUNT_TEXT = "Nur für mein Konto";
export const REPROVISION_TEXT = "Grosse Windows-Updates (Funktionsupdates) können einzelne Apps wieder bereitstellen.";
export const PRIVACY_NOT_SET = "Optionale Diagnosedaten, „Mein Gerät suchen“ und alles, was für den ganzen PC gilt, setzt Sys-Conf nicht – dafür gibt es die Windows-Einstellung.";
export const ACCOUNT_SCOPE = "Gilt nur für dein Konto, nicht für andere Benutzer.";
export const CUSTOM_PROGRAM = "aus dem Preset, nicht von Sys-Conf geprüft";

/** Abzeichen nur bei Einschränkung (Etappe 6): „nur Windows 11“ – „Windows 10 und 11“ steht nirgends mehr. */
export function winOnlyLabel(win: AppWin): string | null {
  return win === "w11" ? "nur Windows 11" : win === "w10" ? "nur Windows 10" : null;
}

/** Hersteller in der Zeile nur, wenn er nicht Microsoft ist (nicht in jeder Zeile wiederholen). */
export function publisherShown(publisher: string): string | null {
  const p = publisher.trim();
  return !p || /^microsoft\b/i.test(p) ? null : p;
}

export const WIN_LABEL: Record<AppWin, string> = { both: "Windows 10 und 11", w10: "Windows 10", w11: "Windows 11" };
export const CATEGORY_TITLE: Record<AppCategory, string> = {
  games: "Spiele und Unterhaltung",
  services: "Microsoft-Dienste",
  office: "Büro und Kommunikation",
  other: "Sonstige",
};
export const CATEGORY_ORDER: AppCategory[] = ["games", "services", "office", "other"];

/** Einstellungsgruppen des Moduls (die Windows-Extras bleiben in Leistung, dürfen aber in Presets). */
export const SETUP_GROUPS = ["privacy", "shell"] as const;

// ---------------------------------------------------------------------------------------------
// Vormerken
// ---------------------------------------------------------------------------------------------

export interface SetupPending {
  settings: Pending;
  apps: Set<string>;
  /** winget-ID → stammt aus einem Preset */
  programs: Map<string, boolean>;
}

export function emptyPending(): SetupPending {
  return { settings: new Map(), apps: new Set(), programs: new Map() };
}

export function pendingTotal(p: SetupPending, settings: SettingState[]): number {
  return pendingCount(p.settings, settings) + p.apps.size + p.programs.size;
}

export function pendingSummary(n: number): string {
  return `${fmtNumber(n)} ${n === 1 ? "Änderung" : "Änderungen"} vorgemerkt`;
}

export function toggleApp(p: SetupPending, id: string, on: boolean): SetupPending {
  const apps = new Set(p.apps);
  if (on) apps.add(id);
  else apps.delete(id);
  return { ...p, apps };
}

/** Programm ankreuzen (case-insensitiv wie winget). */
export function toggleProgram(p: SetupPending, id: string, on: boolean, fromPreset = false): SetupPending {
  const programs = new Map(p.programs);
  for (const k of programs.keys()) if (k.toLowerCase() === id.toLowerCase()) programs.delete(k);
  if (on) programs.set(id, fromPreset);
  return { ...p, programs };
}

/** [Alle Empfehlungen ankreuzen] – nur wählbare Einträge der festen Liste mit Empfehlung. */
export function recommendApps(p: SetupPending, rows: AppRow[]): SetupPending {
  const apps = new Set(p.apps);
  for (const r of rows) if (r.recommended && !r.locked) apps.add(r.id);
  return { ...p, apps };
}

export interface MergeResult {
  pending: SetupPending;
  /** Hinweise: nicht installiert, gibt es hier nicht … */
  notes: string[];
  added: number;
}

/** Preset vormerken (führt nie etwas aus). Unbekanntes hat das Backend schon aussortiert. */
export function mergePreset(p: SetupPending, preset: Preset, settings: SettingState[], appRows: AppRow[] | null): MergeResult {
  let next: SetupPending = { settings: new Map(p.settings), apps: new Set(p.apps), programs: new Map(p.programs) };
  const notes: string[] = [];
  let added = 0;
  for (const s of preset.settings) {
    const st = settings.find((x) => x.id === s.id);
    if (!st) continue;
    if (st.avail === "missing") {
      notes.push(`${st.label}: gibt es auf diesem System nicht – übersprungen.`);
      continue;
    }
    const had = next.settings.has(s.id);
    next = { ...next, settings: setPending(next.settings, settings, [s.id], s.value) };
    if (!had && next.settings.has(s.id)) added++;
  }
  for (const id of preset.apps) {
    const row = appRows?.find((r) => r.id === id);
    if (appRows && !row) {
      notes.push(`App „${id}“ ist nicht installiert – nichts zu tun.`);
      continue;
    }
    if (row?.locked) {
      notes.push(`${row.label}: gesperrt – ${row.locked}`);
      continue;
    }
    if (!next.apps.has(id)) added++;
    next.apps.add(id);
  }
  for (const prog of preset.programs) {
    if (![...next.programs.keys()].some((k) => k.toLowerCase() === prog.id.toLowerCase())) added++;
    next = toggleProgram(next, prog.id, true, !prog.curated);
  }
  if (preset.skipped.length) notes.push(`${preset.skipped.length} ${preset.skipped.length === 1 ? "Eintrag ist" : "Einträge sind"} unbekannt und ${preset.skipped.length === 1 ? "wird" : "werden"} übersprungen.`);
  return { pending: next, notes, added };
}

/** Vorgemerktes, das inzwischen schon so ist oder verschwunden ist, fällt weg. */
export function prune(p: SetupPending, settings: SettingState[], appRows: AppRow[] | null): SetupPending {
  const s: Pending = new Map();
  for (const [id, v] of p.settings) {
    const st = settings.find((x) => x.id === id);
    if (st && !sameValue(st.effective, v)) s.set(id, v);
  }
  const apps = new Set([...p.apps].filter((id) => !appRows || appRows.some((r) => r.id === id && !r.locked)));
  return { settings: s, apps, programs: new Map(p.programs) };
}

/** ID-Regel für winget-IDs aus Presets – Spiegel von `winget::valid_custom_id` (Test vergleicht).
 *  Nur zur Anzeige („ungültige Paket-ID“); verbindlich prüft das Backend. */
export function validProgramId(id: string): boolean {
  return /^[A-Za-z0-9][A-Za-z0-9._+-]{0,127}$/.test(id) && id.includes(".") && !id.endsWith(".") && !id.includes("..");
}

export function setupRequest(p: SetupPending, allUsers: boolean): SetupRequest {
  return {
    settings: [...p.settings].map(([id, value]) => ({ id, value })),
    apps: [...p.apps],
    programs: [...p.programs].map(([id, fromPreset]) => ({ id, fromPreset })),
    allUsers,
  };
}

export function presetSelection(p: SetupPending): PresetSelection {
  return { settings: [...p.settings].map(([id, value]) => ({ id, value })), apps: [...p.apps], programs: [...p.programs.keys()] };
}

// ---------------------------------------------------------------------------------------------
// Sheet: Gruppen und Häkchen
// ---------------------------------------------------------------------------------------------

export interface GroupGate {
  settings: boolean;
  apps: boolean;
  programs: boolean;
  /** [Anwenden] klickbar? (mindestens eine Gruppe läuft) */
  any: boolean;
}

/** Welche Gruppen würden mit diesen Häkchen laufen? Apps brauchen ihr Häkchen, Programme beide. */
export function gate(plan: Pick<SetupPlan, "settingsCount" | "appsCount" | "programsCount">, ack: Ack): GroupGate {
  const settings = plan.settingsCount > 0;
  const apps = plan.appsCount > 0 && ack.apps;
  const programs = plan.programsCount > 0 && ack.programs && ack.licenses;
  return { settings, apps, programs, any: settings || apps || programs };
}

// ---------------------------------------------------------------------------------------------
// Ergebnis
// ---------------------------------------------------------------------------------------------

export const RESULT_LABEL: Record<RowResult, string> = {
  done: "erledigt",
  alreadyDone: "schon erledigt",
  skipped: "übersprungen",
  failed: "fehlgeschlagen",
  rebootNeeded: "Neustart nötig",
};

export function resultKind(r: RowResult): "ok" | "warn" | "err" | "off" {
  return r === "done" ? "ok" : r === "failed" ? "err" : r === "rebootNeeded" || r === "skipped" ? "warn" : "off";
}

export const KIND_LABEL: Record<LogKind, string> = { einstellung: "Einstellung", appEntfernen: "App entfernen", programmInstallieren: "Programm installieren", reparatur: "Reparatur (Checks)" };

export function resultSummary(r: Pick<SetupResult, "rows" | "cancelled">): string {
  const count = (k: RowResult) => r.rows.filter((x) => x.result === k).length;
  const parts: string[] = [];
  const done = count("done") + count("rebootNeeded");
  if (done) parts.push(`${done} erledigt`);
  if (count("alreadyDone")) parts.push(`${count("alreadyDone")} schon erledigt`);
  if (count("skipped")) parts.push(`${count("skipped")} übersprungen`);
  if (count("failed")) parts.push(`${count("failed")} fehlgeschlagen`);
  if (r.cancelled) parts.push("angehalten");
  return parts.length ? parts.join(" · ") : "Nichts zu tun";
}

/** Mehrere Registry-Werte einer Zeile (z. B. „Vorgeschlagene Inhalte“) als eine Zeile. */
export function mergeRows<T extends { uiGroup: string | null; result?: RowResult; action?: string }>(rows: T[]): T[] {
  const out: T[] = [];
  for (const r of rows) {
    if (r.uiGroup && out.some((x) => x.uiGroup === r.uiGroup && x.result === r.result && x.action === r.action)) continue;
    out.push(r);
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Updates
// ---------------------------------------------------------------------------------------------

export const UPDATE_CATEGORY_LABEL: Record<UpdateCategory, string> = { security: "Sicherheit", driver: "Treiber", quality: "Qualität", other: "Sonstige" };
const UPDATE_ORDER: UpdateCategory[] = ["security", "quality", "driver", "other"];

/** Ungefähre Grösse (de-CH, 1024er-Schritte wie im Explorer); unbekannt → „–“. */
export function updateSize(bytes: number | null): string {
  if (bytes === null || !Number.isFinite(bytes) || bytes <= 0) return "–";
  return `ca. ${fmtBytes(bytes)}`;
}

export function sortUpdates(list: UpdateItem[]): UpdateItem[] {
  return [...list].sort((a, b) => UPDATE_ORDER.indexOf(a.category) - UPDATE_ORDER.indexOf(b.category) || a.title.localeCompare(b.title, "de"));
}

export function updatesSummary(list: UpdateItem[]): string {
  if (!list.length) return "Keine ausstehenden Updates gefunden.";
  const parts = UPDATE_ORDER.map((c) => [c, list.filter((u) => u.category === c).length] as const)
    .filter(([, n]) => n > 0)
    .map(([c, n]) => `${n} ${UPDATE_CATEGORY_LABEL[c]}`);
  const reboot = list.some((u) => u.reboot) ? " · teils mit Neustart" : "";
  return `${fmtNumber(list.length)} ${list.length === 1 ? "Update" : "Updates"} ausstehend: ${parts.join(", ")}${reboot}`;
}

/** „Suche läuft … 12 s“ / „1 Min 05 s“ – nur die Zeit, nie ein erfundener Prozentwert. */
export function searchElapsed(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  if (s < 60) return `Suche läuft … ${s} s`;
  return `Suche läuft … ${Math.floor(s / 60)} Min ${String(s % 60).padStart(2, "0")} s`;
}

// ---------------------------------------------------------------------------------------------
// Protokoll
// ---------------------------------------------------------------------------------------------

export function logLine(e: { kind: LogKind; label: string; result: RowResult }): string {
  return `${KIND_LABEL[e.kind]}: ${e.label} – ${RESULT_LABEL[e.result]}`;
}

export function foreignLogText(n: number): string {
  if (!n) return "";
  return `${n} ${n === 1 ? "Eintrag stammt" : "Einträge stammen"} von einem anderen PC oder Benutzer und ${n === 1 ? "wird" : "werden"} hier nicht angezeigt.`;
}

// ---------------------------------------------------------------------------------------------
// Bericht „Einrichtung“ – nur lesen, nie ändern
// ---------------------------------------------------------------------------------------------

export const LOG_IN_REPORT = 10;

/** Datum ohne Sekunden (Tag + Stunde:Minute) – nie auf die Sekunde genau. */
function reportWhen(at: number): string {
  return fmtDateTime(at);
}

export function setupSection(st: SetupState | null, settings: SettingState[] | null, log: LogInfo | null): ReportSection {
  const section: ReportSection = { id: "setup", title: "Einrichtung", rows: [], tables: [], notes: [] };
  if (!st) {
    section.notes!.push("Der Zustand des Moduls Einrichten konnte nicht gelesen werden.");
    return section;
  }
  section.rows.push({ label: "winget", value: st.winget.available ? `verfügbar${st.winget.version ? ` (App Installer ${st.winget.version})` : ""}` : "nicht verfügbar" });
  section.rows.push({ label: "Apps der Liste noch installiert", value: st.apps.available ? (st.apps.rows.length ? st.apps.rows.map((r) => r.label).join(", ") : "keine") : "nicht verfügbar" });
  if (st.keyboard.id) section.rows.push({ label: "Tastaturlayout", value: [st.keyboard.language, st.keyboard.layout].filter(Boolean).join(" – ") || st.keyboard.id });
  const setRows: string[][] = [];
  if (settings) {
    for (const g of SETUP_GROUPS) {
      for (const r of rowsOf(settings, g)) {
        const value = r.avail === "missing" ? "gibt es hier nicht" : r.value ? valueLabel({ group: g, options: r.options }, r.value) + (r.unset ? " (nicht gesetzt)" : "") : r.unset ? "nicht gesetzt (Windows-Standard)" : "nicht verfügbar";
        setRows.push([r.label, value + (r.avail === "policy" ? " (durch Richtlinie festgelegt)" : "")]);
      }
    }
  }
  section.tables.push({ title: "Verwaltete Einstellungen", columns: ["Einstellung", "Zustand"], rows: setRows, empty: "nicht verfügbar" });
  const entries = (log ?? st.log).entries.slice(0, LOG_IN_REPORT);
  section.tables.push({
    title: "Letzte Einträge im Protokoll",
    columns: ["Zeitpunkt", "Schritt", "Ergebnis"],
    rows: entries.map((e) => [reportWhen(e.at), `${KIND_LABEL[e.kind]}: ${e.label}`, RESULT_LABEL[e.result]]),
    empty: "keine",
  });
  section.notes!.push("Der Bericht liest nur – er ändert nichts und installiert nichts.");
  return section;
}

// ---- Von Hand installieren (Etappe 6) ------------------------------------------------------
// Programme, die Sys-Conf NICHT installiert: keine Häkchen, nichts davon lässt sich vormerken oder in
// ein Preset schreiben. Die Knöpfe schicken nur eine Link-ID; die Adresse steht im Backend (links.rs,
// Regel 21). Kein Download, kein Installer, keine Store-Quelle über winget.

export interface HandLink {
  /** ID aus links.rs (LINKS) – Test vergleicht */
  id: string;
  label: string;
}
export interface HandInstall {
  /** keine winget-ID (ohne Punkt) – kann darum nie als Programm vorgemerkt werden */
  key: string;
  name: string;
  text: string;
  links: HandLink[];
}

export const HAND_INSTALL: HandInstall[] = [
  {
    key: "hand-sophos-endpoint",
    name: "Sophos Endpoint",
    text: "Installer in Sophos Central herunterladen, vorher prüfen, ob du im richtigen Konto bist. Der Installer gehört zu diesem Konto: nicht weitergeben und nach der Installation löschen.",
    links: [{ id: "sophos-central", label: "Sophos Central öffnen" }],
  },
  {
    key: "hand-sophos-connect",
    name: "Sophos Connect (VPN)",
    text: "Gibt es im VPN-Portal der jeweiligen Firewall.",
    links: [],
  },
  {
    key: "hand-starface",
    name: "STARFACE App",
    text: "Die Hauptversion der App muss zur Telefonanlage passen (die ersten zwei Zahlen, z. B. 10.0).",
    links: [
      { id: "starface-app", label: "STARFACE App" },
      { id: "starface-versions", label: "Alle Versionen" },
    ],
  },
  {
    key: "hand-pcmanager",
    name: "Microsoft PC Manager",
    text: "Nur über den Microsoft Store und nicht in jeder Region verfügbar. Zeigt der Store keinen Installieren-Knopf, bietet Microsoft die App hier nicht an.",
    links: [{ id: "pcmanager-store", label: "Im Store öffnen" }],
  },
];

// ---- Browser (Etappe 7) -------------------------------------------------------------------
/** Zeilen-Abzeichen „nur dieses Konto“ (winget installiert pro Benutzer, laut Manifest) */
export const USER_SCOPE_TEXT = "Wird nur für das aktuelle Konto installiert";
export const USER_SCOPE_TITLE = "Wird nur für das Konto installiert, unter dem Sys-Conf läuft (winget wählt den Installer „für den aktuellen Benutzer“).";
/** Warnung über der Liste, wenn Sys-Conf unter einem anderen Administratorkonto läuft */
export function otherAccountWarning(runAs: string, session: string | null): string {
  return `Sys-Conf läuft unter dem Konto „${runAs}“${session ? `, angemeldet ist „${session}“` : ""}. Programme mit „nur dieses Konto“ landen bei „${runAs}“. Für das eigene Konto: Sys-Conf ohne Adminrechte starten.`;
}
/** Programme, die zur Gruppe „Browser“ gehören, oben und zuklappbar */
export function splitPrograms<T extends { group?: string }>(list: T[]): { browsers: T[]; others: T[] } {
  return { browsers: list.filter((p) => p.group === "browser"), others: list.filter((p) => p.group !== "browser") };
}

export const HAND_INSTALL_INTRO = "Diese Programme installiert Sys-Conf nicht – es öffnet nur die offizielle Seite. Nichts davon lässt sich vormerken oder in ein Preset schreiben.";
export const HAND_ELEVATED_NOTE = "Sys-Conf läuft als Administrator – die Seite öffnet sich trotzdem ohne Adminrechte (über den Explorer). Klappt das nicht, steht hier die Adresse zum Kopieren.";
