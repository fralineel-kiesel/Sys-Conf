// Modul „Leistung“: reine Logik (von Node getestet: scripts/perf.test.ts).
// Zeilen bilden, Vormerken, Modus-Vormerkung, Texte, Bericht-Abschnitt.
//
// Die Wahrheit liegt im Backend: Whitelist, erlaubte Werte, Modus-Tabellen und Erkennung
// „Aktuell: …“ kommen fertig aus `perf_state` (src-tauri/src/perf/). Hier wird nur vorgemerkt –
// geschrieben wird ausschliesslich über Plan → Sheet → Anwenden (EIN Schreibweg).
import { fmtDateTime } from "./format.ts";
import type { ReportSection } from "./report.ts";
import type { ApplyResult, Avail, HistoryInfo, ModeId, ModeInfo, Outcome, OutcomeRow, PerfGroup, PerfKind, PerfOpt, PerfState, PerfValue, PlanRequest, SettingState, StartupEntry } from "./perftypes.ts";

export const PERF_HINT = "Änderungen wirken sofort, du kannst sie jederzeit rückgängig machen.";
export const HISTORY_HELP =
  "Sys-Conf merkt sich nur die Einstellungen, die es selbst ändern kann. Das ist kein Windows-Wiederherstellungspunkt und keine Sicherung der Registry.";
export const VISUAL_SCOPE = "Gilt nur für dein Konto, nicht für andere Benutzer.";
export const TASKMGR_HINT = "Weitere Autostarts (geplante Aufgaben, Store-Apps, Dienste) findest du im Task-Manager.";
export const BG_APPS_WIN11 = "Hintergrund-Apps: Unter Windows 11 pro App einstellbar (Apps → Installierte Apps → Erweiterte Optionen).";
export const BG_APPS_WIN10 = "Hintergrund-Apps: Den Schalter von Windows 10 setzt Sys-Conf nicht – dafür gibt es keinen belegten Weg. Hier geht's zur Windows-Einstellung.";
export const NO_POWER_MODE = "Den Windows-Energiemodus gibt es auf diesem System nicht – Sys-Conf stellt hier den Energiesparplan um.";
export const MODE_ONLY_BALANCED = "Der Energiemodus wirkt laut Microsoft nur mit dem Energiesparplan „Ausgewogen“ – gerade ist ein anderer Plan aktiv.";
export const NO_HIBERNATE = "Der Ruhezustand ist ausgeschaltet – Schnellstart wirkt dann nicht.";
/** Höchstens so viele Snapshots pro Gerät/Benutzer (wie snapshot.rs MAX_PER_OWNER) */
export const MAX_HISTORY = 10;

export const GROUP_TITLE: Record<PerfGroup, string> = {
  power: "ENERGIE",
  visual: "VISUELLE EFFEKTE",
  startup: "AUTOSTART-PROGRAMME",
  extras: "WINDOWS-EXTRAS",
  privacy: "DATENSCHUTZ",
  shell: "EXPLORER, TASKLEISTE UND START",
};

export const MODE_LABEL: Record<ModeId, string> = { saver: "Sparsam", balanced: "Ausgewogen", performance: "Leistung" };

// ---------------------------------------------------------------------------------------------
// Werte
// ---------------------------------------------------------------------------------------------

export function sameValue(a: PerfValue | null | undefined, b: PerfValue | null | undefined): boolean {
  if (!a || !b) return false;
  if (a.k !== b.k) return false;
  if (a.k === "unset") return true;
  return (a as { v: unknown }).v === (b as { v: unknown }).v;
}

/** Sekunden → „5 Min“, „1 Std“, „nie“ (wie power::timeout_text in Rust). */
export function timeoutText(secs: number): string {
  if (secs === 0) return "nie";
  if (secs < 60) return `${secs} s`;
  if (secs % 3600 === 0) return `${secs / 3600} Std`;
  if (secs > 3600) return `${Math.floor(secs / 3600)} Std ${Math.floor((secs % 3600) / 60)} Min`;
  return `${Math.floor(secs / 60)} Min`;
}

/** Text für einen Wert (wie value_text in Rust, für die Anzeige vorgemerkter Werte). */
export function valueLabel(s: Pick<SettingState, "group" | "options">, v: PerfValue | null): string {
  if (!v) return "nicht lesbar";
  switch (v.k) {
    case "bool":
      return s.group === "startup" ? (v.v ? "eingeschaltet" : "ausgeschaltet") : v.v ? "an" : "aus";
    case "num":
      // Auswahl (Etappe 5) hat eigene Beschriftungen; Zeitlimits fallen auf den Zeit-Text zurück
      return s.options.find((o) => sameValue(o.value, v))?.label ?? timeoutText(v.v);
    case "guid":
      return s.options.find((o) => sameValue(o.value, v))?.label ?? "unbekannt";
    case "raw":
      return "Rohwert";
    case "unset":
      return "nicht gesetzt (Windows-Standard)";
  }
}

// ---------------------------------------------------------------------------------------------
// Zeilen (mehrere Registry-Werte = eine Zeile, z. B. „Vorgeschlagene Inhalte“)
// ---------------------------------------------------------------------------------------------

export interface PerfRow {
  /** erste ID (bzw. uiGroup) */
  key: string;
  ids: string[];
  label: string;
  help: string;
  kind: PerfKind;
  group: PerfGroup;
  /** gemeinsamer wirksamer Wert; null = unbekannt oder uneinheitlich */
  value: PerfValue | null;
  mixed: boolean;
  /** alle Werte „nicht gesetzt“ (Windows-Standard) */
  unset: boolean;
  avail: Avail;
  why: string;
  admin: boolean;
  relogin: boolean;
  win11Only: boolean;
  options: PerfOpt[];
}

/** Wichtigster Zustand mehrerer Werte (gesperrt schlägt alles). */
const AVAIL_ORDER: Avail[] = ["policy", "missing", "unreadable", "readonly", "admin", "ok"];

export function rowsOf(settings: SettingState[], group: PerfGroup): PerfRow[] {
  const out: PerfRow[] = [];
  const byKey = new Map<string, SettingState[]>();
  for (const s of settings.filter((x) => x.group === group)) {
    const key = s.uiGroup ?? s.id;
    if (!byKey.has(key)) byKey.set(key, []);
    byKey.get(key)!.push(s);
  }
  for (const [key, list] of byKey) {
    const first = list[0];
    const values = list.map((s) => s.effective);
    const allSame = values.every((v) => sameValue(v, values[0]));
    const avail = AVAIL_ORDER.find((a) => list.some((s) => s.avail === a)) ?? "ok";
    out.push({
      key,
      ids: list.map((s) => s.id),
      label: first.label,
      help: first.help,
      kind: first.kind,
      group,
      value: allSame ? values[0] : null,
      mixed: !allSame && values.every((v) => v !== null),
      unset: list.every((s) => s.value?.k === "unset"),
      avail,
      why: list.find((s) => s.avail === avail)?.why ?? "",
      admin: list.some((s) => s.admin),
      relogin: list.some((s) => s.relogin),
      win11Only: list.some((s) => s.win11Only),
      options: first.options,
    });
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Vormerken (es wird noch nichts geändert)
// ---------------------------------------------------------------------------------------------

export type Pending = Map<string, PerfValue>;

/** Werte vormerken. Entspricht ein Wert schon dem Ist-Zustand, fällt er aus der Liste. */
export function setPending(p: Pending, settings: SettingState[], ids: string[], v: PerfValue): Pending {
  const next = new Map(p);
  for (const id of ids) {
    const s = settings.find((x) => x.id === id);
    if (!s) continue;
    if (sameValue(s.effective, v)) next.delete(id);
    else next.set(id, v);
  }
  return next;
}

/** Ist die Einstellung für einen Modus vormerkbar? (lesbar und änderbar, ggf. mit Adminrechten) */
function modeTargetable(s: SettingState | undefined): s is SettingState {
  return !!s && (s.avail === "ok" || s.avail === "admin") && s.effective !== null;
}

/** Modus vormerken: seine Zielwerte, soweit sie vom Ist-Zustand abweichen. */
export function applyMode(p: Pending, settings: SettingState[], mode: ModeInfo): Pending {
  let next = new Map(p);
  for (const t of mode.targets) {
    const s = settings.find((x) => x.id === t.id);
    if (!modeTargetable(s)) continue;
    next = setPending(next, settings, [t.id], t.value);
  }
  return next;
}

/** Passt die Vormerkung (zusammen mit dem Ist-Zustand) noch ganz zum Modus? */
export function modeStillPending(p: Pending, settings: SettingState[], mode: ModeInfo): boolean {
  return mode.targets.every((t) => {
    const s = settings.find((x) => x.id === t.id);
    if (!modeTargetable(s)) return true;
    return sameValue(p.get(t.id) ?? s.effective, t.value);
  });
}

/** Anzahl vorgemerkter Zeilen (mehrere Werte einer Zeile zählen einmal). */
export function pendingCount(p: Pending, settings: SettingState[]): number {
  const keys = new Set<string>();
  for (const id of p.keys()) {
    const s = settings.find((x) => x.id === id);
    keys.add(s?.uiGroup ?? id);
  }
  return keys.size;
}

export function pendingText(n: number): string {
  return `${n} ${n === 1 ? "Änderung" : "Änderungen"} vorgemerkt`;
}

export function planRequest(p: Pending, mode: ModeId | null): PlanRequest {
  return { changes: [...p].map(([id, value]) => ({ id, value })), mode, restore: null };
}

export function restoreRequest(snapshotId: string): PlanRequest {
  return { changes: [], mode: null, restore: snapshotId };
}

/** Ist-Zustand vorgemerkter Einträge, die es nicht mehr gibt, aus der Vormerkung entfernen. */
export function prunePending(p: Pending, settings: SettingState[]): Pending {
  const next: Pending = new Map();
  for (const [id, v] of p) {
    const s = settings.find((x) => x.id === id);
    if (s && !sameValue(s.effective, v)) next.set(id, v);
  }
  return next;
}

// ---------------------------------------------------------------------------------------------
// Autostart
// ---------------------------------------------------------------------------------------------

export function startupSummary(entries: StartupEntry[]): string {
  const on = entries.filter((e) => e.enabled === true).length;
  const off = entries.filter((e) => e.enabled === false).length;
  const unclear = entries.length - on - off;
  return `${on} eingeschaltet · ${off} ausgeschaltet${unclear ? ` · ${unclear} unklar` : ""}`;
}

/** Langer Pfad → Anfang … Ende (volle Länge im Tooltip). */
export function shortPath(path: string, max = 56): string {
  if (path.length <= max) return path;
  const head = Math.ceil((max - 1) * 0.45);
  const tail = max - 1 - head;
  return `${path.slice(0, head)}…${path.slice(path.length - tail)}`;
}

// ---------------------------------------------------------------------------------------------
// Verlauf, Ergebnis
// ---------------------------------------------------------------------------------------------

const pad2 = (n: number) => String(n).padStart(2, "0");

/** Unix-Sekunden → „07.12., 08:41“ */
export function fmtStamp(unix: number): string {
  const d = new Date(unix * 1000);
  return `${pad2(d.getDate())}.${pad2(d.getMonth() + 1)}., ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/** Knopf im Kopf: „Rückgängig: Modus Leistung vom 07.12., 08:41“ */
export function undoLabel(h: HistoryInfo): string | null {
  const last = h.entries[0];
  if (!last) return null;
  const what = last.label.replace(/ angewendet$/, "");
  return `Rückgängig: ${what} vom ${fmtStamp(last.at)}`;
}

export const OUTCOME_LABEL: Record<Outcome, string> = { changed: "geändert", same: "unverändert", skipped: "übersprungen", failed: "fehlgeschlagen" };

export function outcomeKind(o: Outcome): "ok" | "warn" | "err" | "off" {
  return o === "changed" ? "ok" : o === "failed" ? "err" : o === "skipped" ? "warn" : "off";
}

/** Mehrere Werte einer Zeile (uiGroup) zu einer Ergebniszeile zusammenfassen. */
export function mergeOutcomes(rows: OutcomeRow[]): OutcomeRow[] {
  const out: OutcomeRow[] = [];
  const rank: Outcome[] = ["failed", "skipped", "changed", "same"];
  for (const r of rows) {
    const prev = r.uiGroup ? out.find((x) => x.uiGroup === r.uiGroup) : undefined;
    if (!prev) {
      out.push({ ...r });
      continue;
    }
    if (rank.indexOf(r.result) < rank.indexOf(prev.result)) {
      prev.result = r.result;
      prev.reason = r.reason;
    }
    prev.needsAdmin ||= r.needsAdmin;
    prev.relogin ||= r.relogin;
  }
  return out;
}

export function outcomeSummary(r: Pick<ApplyResult, "rows">): string {
  const rows = mergeOutcomes(r.rows);
  const n = (o: Outcome) => rows.filter((x) => x.result === o).length;
  const parts = [`${n("changed")} geändert`];
  for (const o of ["same", "skipped", "failed"] as Outcome[]) if (n(o)) parts.push(`${n(o)} ${OUTCOME_LABEL[o]}`);
  return parts.join(" · ");
}

// ---------------------------------------------------------------------------------------------
// Zusammenfassungen (Übersicht, Bericht)
// ---------------------------------------------------------------------------------------------

/** Visuelle Effekte zusammengefasst (ohne Transparenz, ClearType und Hauptschalter). */
export function visualSummary(settings: SettingState[]): string {
  const fx = settings.filter((s) => s.group === "visual" && s.kind === "toggle" && s.id !== "visual.transparency" && s.id !== "visual.uieffects" && s.effective?.k === "bool");
  if (!fx.length) return "nicht verfügbar";
  const off = fx.filter((s) => s.effective?.k === "bool" && !s.effective.v).length;
  if (off === 0) return "alle an (Windows-Standard)";
  if (off === fx.length) return "reduziert (alle aus)";
  return `Benutzerdefiniert (${off} von ${fx.length} Effekten aus)`;
}

export function currentModeText(st: Pick<PerfState, "currentMode">): string {
  return st.currentMode ? MODE_LABEL[st.currentMode] : "Benutzerdefiniert";
}

/** Energie kurz: Modus (Netz) bzw. Plan. */
export function powerSummary(st: PerfState): string {
  const byId = (id: string) => st.settings.find((s) => s.id === id);
  const mode = byId("power.mode.ac");
  if (st.caps.powerMode && mode?.effective) return `Energiemodus ${valueLabel(mode, mode.effective)}`;
  const scheme = byId("power.scheme");
  return scheme?.effective ? `Plan ${valueLabel(scheme, scheme.effective)}` : "nicht verfügbar";
}

function row(st: PerfState, id: string): { label: string; value: string } | null {
  const s = st.settings.find((x) => x.id === id);
  if (!s) return null;
  let value: string;
  if (s.avail === "missing") value = "nicht vorhanden";
  else if (!s.value) value = "nicht verfügbar";
  else if (s.value.k === "unset") value = s.effective?.k === "bool" ? `${s.effective.v ? "an" : "aus"} (nicht gesetzt, Windows-Standard)` : "nicht gesetzt (Windows-Standard)";
  else value = valueLabel(s, s.effective);
  if (s.avail === "policy") value += " (durch Richtlinie festgelegt)";
  return { label: s.label, value };
}

/** Berichtsabschnitt „Leistung & Einstellungen“ – nur lesen, nie ändern. Keine Argumente in Befehlen. */
export function perfSection(st: PerfState | null): ReportSection {
  const section: ReportSection = { id: "perf", title: "Leistung & Einstellungen", rows: [], tables: [], notes: [] };
  if (!st) {
    section.notes!.push("Die Einstellungen konnten nicht gelesen werden.");
    return section;
  }
  const push = (r: { label: string; value: string } | null) => r && section.rows.push(r);
  section.rows.push({ label: "Modus", value: currentModeText(st) });
  const ids = st.settings.filter((s) => s.group === "power").map((s) => s.id);
  for (const id of ids) push(row(st, id));
  section.rows.push({ label: "Visuelle Effekte", value: visualSummary(st.settings) });
  push(row(st, "visual.transparency"));
  push(row(st, "visual.fontsmoothing"));
  for (const r of rowsOf(st.settings, "extras")) {
    push(r.ids.length === 1 ? row(st, r.ids[0]) : { label: r.label, value: r.mixed ? "uneinheitlich" : r.value ? valueLabel({ group: "extras", options: [] }, r.value) + (r.unset ? " (nicht gesetzt, Windows-Standard)" : "") : "nicht verfügbar" });
  }
  section.rows.push({ label: "Autostart", value: startupSummary(st.startup) });
  const last = st.history.entries[0];
  section.rows.push({ label: "Letzte Änderung durch Sys-Conf", value: last ? `${fmtDateTime(last.at)} – ${last.label}` : "keine" });
  const on = st.startup.filter((e) => e.enabled === true);
  section.tables.push({
    title: "Eingeschaltete Autostart-Programme",
    // Nur der Programmpfad – nie die Befehlszeile mit Argumenten (kann Zugangsdaten enthalten)
    columns: ["Name", "Hersteller", "Quelle", "Programm"],
    rows: on.map((e) => [e.name, e.publisher ?? "unbekannt", e.sourceLabel, e.path]),
    empty: "keine",
  });
  section.notes!.push("Der Bericht liest die Einstellungen nur – er ändert nichts.");
  return section;
}
