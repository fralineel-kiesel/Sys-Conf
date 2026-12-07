// Modul „Checks“: reine Logik (getestet in scripts/checks.test.ts) – Zusammenfassung,
// Sortierung, Texte, Übersicht und Berichtsabschnitt „Prüfungen“.
// Die Bewertungen selbst stehen im Backend (src-tauri/src/checks/), hier wird nur gezählt,
// sortiert und dargestellt.
import { fmtDateTime, fmtMhz, fmtNumber } from "./format.ts";
import type { ReportRow, ReportSection, ReportTable } from "./report.ts";
import type { CheckGroup, CheckRun, CheckStatus, CoolingEnd, CoolingResult, Finding } from "./checktypes.ts";

/** So viele Prüfungen laufen gleichzeitig (jede hat ihr eigenes Zeitlimit im Backend). */
export const PARALLEL_JOBS = 3;

/** Kühlungs-Check: erlaubte Dauern (Minuten) und feste Phasen – wie checks/cooling.rs. */
export const COOLING_MINUTES = [1, 3, 5] as const;
export const COOLING_BASELINE_S = 10;
export const COOLING_COOLDOWN_S = 30;
/** Abfrage-Takt während des Laufs (hält zugleich den Watchdog im Backend wach). */
export const COOLING_POLL_MS = 1000;

export const GROUPS: { id: CheckGroup; title: string; name: string }[] = [
  { id: "hardware", title: "HARDWARE-ZUSTAND", name: "Hardware-Zustand" },
  { id: "windows", title: "WINDOWS & TREIBER", name: "Windows & Treiber" },
  { id: "security", title: "SICHERHEIT", name: "Sicherheit" },
  { id: "win11", title: "WINDOWS-11-BEREITSCHAFT", name: "Windows-11-Bereitschaft" },
];

export const STATUS_LABEL: Record<CheckStatus, string> = {
  good: "in Ordnung",
  hint: "Hinweis",
  problem: "Problem",
  unknown: "nicht prüfbar",
};

export function statusKind(s: CheckStatus): "ok" | "warn" | "err" | "off" {
  return s === "good" ? "ok" : s === "hint" ? "warn" : s === "problem" ? "err" : "off";
}

const ORDER: Record<CheckStatus, number> = { problem: 0, hint: 1, unknown: 2, good: 3 };

export const VERDICT_ID = "win11-verdict";

/**
 * Was zählt in der Zusammenfassung? Die Windows-11-Gruppe zählt nur unter Windows 10 –
 * und dann nur als EIN Eintrag (das Gesamturteil). Unter Windows 11 zählt sie gar nicht.
 */
export function countable(findings: Finding[], isWin11: boolean): Finding[] {
  return findings.filter((f) => f.group !== "win11" || (!isWin11 && f.id === VERDICT_ID));
}

export interface Summary {
  problem: number;
  hint: number;
  good: number;
  unknown: number;
}

/** „Nicht prüfbar“ zählt nie als „in Ordnung“. */
export function summarize(findings: Finding[], isWin11: boolean): Summary {
  const s: Summary = { problem: 0, hint: 0, good: 0, unknown: 0 };
  for (const f of countable(findings, isWin11)) s[f.status]++;
  return s;
}

/** „2 Probleme · 1 Hinweis · 12 in Ordnung · 1 nicht prüfbar“ */
export function summaryText(s: Summary): string {
  const parts = [
    `${s.problem} ${s.problem === 1 ? "Problem" : "Probleme"}`,
    `${s.hint} ${s.hint === 1 ? "Hinweis" : "Hinweise"}`,
    `${s.good} in Ordnung`,
    `${s.unknown} nicht prüfbar`,
  ];
  return parts.join(" · ");
}

/** Gesamtzustand für Punkt/Farbe: rot vor gelb vor grün; nur graue → grau. */
export function overallStatus(s: Summary): CheckStatus {
  if (s.problem) return "problem";
  if (s.hint) return "hint";
  if (s.good) return "good";
  return "unknown";
}

/** Auffälliges zuerst (Problem, Hinweis, nicht prüfbar), dann in Ordnung – sonst Reihenfolge des Backends. */
export function sortFindings(list: Finding[]): Finding[] {
  return list
    .map((f, i) => ({ f, i }))
    .sort((a, b) => ORDER[a.f.status] - ORDER[b.f.status] || a.i - b.i)
    .map((x) => x.f);
}

/** Eine Gruppe aufteilen: sichtbar (auffällig + nicht prüfbar) und eingeklappt („7 in Ordnung“). */
export function splitGroup(list: Finding[]): { shown: Finding[]; collapsed: Finding[] } {
  const sorted = sortFindings(list);
  return { shown: sorted.filter((f) => f.status !== "good"), collapsed: sorted.filter((f) => f.status === "good") };
}

/** Windows-11-Gruppe: Gesamturteil und die einzelnen Kriterien getrennt. */
export function win11Parts(list: Finding[]): { verdict: Finding | null; criteria: Finding[] } {
  return { verdict: list.find((f) => f.id === VERDICT_ID) ?? null, criteria: list.filter((f) => f.id !== VERDICT_ID) };
}

/** Die wichtigsten Befunde für die Übersicht: Probleme vor Hinweisen, höchstens `n`. */
export function topFindings(findings: Finding[], isWin11: boolean, n = 3): Finding[] {
  return sortFindings(countable(findings, isWin11).filter((f) => f.status === "problem" || f.status === "hint")).slice(0, n);
}

/** Unix-Sekunden → "02.12.2026, 14:30" */
export function fmtRunTime(unix: number): string {
  return fmtDateTime(unix);
}

/**
 * Beschriftung der Öffnen-Buttons – die IDs stehen fest im Backend (checks/open.rs),
 * das Frontend schickt nur die ID. Test: jede ID aus open.rs hat hier denselben Text.
 */
export const OPEN_LABEL: Record<string, string> = {
  windowsupdate: "Windows Update öffnen",
  updatehistory: "Updateverlauf öffnen",
  storagesense: "Speicheroptimierung öffnen",
  activation: "Aktivierung öffnen",
  about: "Info (Geräteinfo) öffnen",
  recovery: "Neustart-Optionen öffnen",
  security: "Windows-Sicherheit öffnen",
  virus: "Viren- & Bedrohungsschutz öffnen",
  firewall: "Firewall & Netzwerkschutz öffnen",
  devicesecurity: "Gerätesicherheit öffnen",
  devmgmt: "Geräte-Manager öffnen",
  eventvwr: "Ereignisanzeige öffnen",
  taskmgr: "Task-Manager öffnen",
  bitlocker: "BitLocker-Verwaltung öffnen",
  tpm: "TPM-Verwaltung öffnen",
  msinfo: "Systeminformationen öffnen",
  appsfeatures: "Installierte Apps öffnen",
  backgroundapps: "Hintergrund-Apps öffnen",
  privacy: "Datenschutzeinstellungen öffnen",
  language: "Spracheinstellungen öffnen",
  appinstaller: "App Installer im Store öffnen",
};

/** Fortschritt „5 von 19“. */
export function progressText(done: number, total: number): string {
  return `${done} von ${total} Prüfungen`;
}

// ---- Kühlungs-Check ---------------------------------------------------------------

export function fmtC(v: number | null | undefined): string {
  return v == null || !Number.isFinite(v) ? "–" : `${fmtNumber(Math.round(v))} °C`;
}

export function fmtClock(v: number | null | undefined): string {
  return v == null || !Number.isFinite(v) ? "–" : fmtMhz(v);
}

export function phaseLabel(p: string | null): string {
  switch (p) {
    case "baseline":
      return "Ruhewert messen";
    case "load":
      return "Volllast";
    case "cooldown":
      return "Abkühlen";
    default:
      return "";
  }
}

export const COOLING_END_TEXT: Record<CoolingEnd, string> = {
  done: "fertig",
  limit: "Abgebrochen: Temperaturgrenze 10 Sekunden lang erreicht.",
  user: "Abgebrochen – nicht bewertet.",
  hidden: "Abgebrochen, weil die Seite nicht mehr sichtbar war – nicht bewertet.",
  closing: "Abgebrochen, weil Sys-Conf beendet wurde.",
  watchdog: "Abgebrochen, weil die Oberfläche nicht mehr reagiert hat – nicht bewertet.",
  readFailed: "Abgebrochen: CPU-Temperatur mehrmals nicht lesbar – nicht bewertet.",
  sleep: "Abgebrochen: Energiesparen oder Ruhezustand erkannt – nicht bewertet.",
};

/** Verbleibende Zeit "1:05" */
export function fmtRemaining(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Kennzahlen eines Kühlungs-Checks (Ansicht und Bericht). */
export function coolingRows(r: CoolingResult): ReportRow[] {
  const rows: ReportRow[] = [
    { label: "Ergebnis", value: `${STATUS_LABEL[r.status]} – ${r.verdict}` },
    { label: "Durchgeführt", value: `${fmtRunTime(r.at)}, ${r.minutes} min Volllast` },
    { label: "Ruhewert", value: fmtC(r.baseline) },
    { label: "Höchstwert unter Last", value: fmtC(r.max) },
    { label: "Mittel unter Last", value: fmtC(r.meanLoad) },
    { label: "Takt zu Beginn / am Ende", value: `${fmtClock(r.clockStart)} / ${fmtClock(r.clockEnd)}` },
    { label: "Nach dem Abkühlen", value: fmtC(r.afterCooldown) },
  ];
  if (r.throttleShare != null) rows.push({ label: "Drosselung", value: `in ${fmtNumber(Math.round(r.throttleShare * 100))} % der Messungen` });
  rows.push({ label: "Temperaturgrenze", value: fmtC(r.limit) });
  if (r.onBattery) rows.push({ label: "Stromversorgung", value: "Akku (Ergebnis evtl. verfälscht)" });
  return rows;
}

// ---- Bericht ---------------------------------------------------------------------

/** Abschnitt „Prüfungen“ – startet nie eine Prüfung, nimmt nur das gespeicherte Ergebnis. */
export function checksSection(run: CheckRun | null, cooling: CoolingResult | null, isWin11: boolean): ReportSection {
  const section: ReportSection = { id: "checks", title: "Prüfungen", rows: [], tables: [], notes: [] };
  if (!run) {
    section.rows.push({ label: "Ergebnis", value: "Noch nicht geprüft" });
    section.notes!.push("Auf diesem Gerät wurde „Prüfung starten“ im Modul Checks noch nie ausgeführt. Der Bericht startet keine Prüfung.");
  } else {
    const sum = summarize(run.findings, isWin11);
    section.rows.push({ label: "Geprüft am", value: fmtRunTime(run.at) });
    section.rows.push({ label: "Ergebnis", value: summaryText(sum) });
    if (!run.admin) section.rows.push({ label: "Adminrechte", value: "nein – einzelne Prüfungen waren nur eingeschränkt möglich" });
    for (const g of GROUPS) {
      let list = run.findings.filter((f) => f.group === g.id);
      if (!list.length) continue;
      if (g.id === "win11") {
        // Urteil zuerst, dann die Kriterien
        const { verdict, criteria } = win11Parts(list);
        list = verdict ? [verdict, ...criteria] : criteria;
      } else {
        list = sortFindings(list);
      }
      const table: ReportTable = {
        title: g.id === "win11" && isWin11 ? "Hardware-Anforderungen von Windows 11 (zur Information)" : g.name,
        columns: ["Status", "Prüfung", "Wert", "Erklärung / Was tun"],
        rows: list.map((f) => [STATUS_LABEL[f.status], f.title, f.value, explainAndSteps(f)]),
      };
      section.tables.push(table);
    }
  }
  if (cooling) {
    section.tables.push({ title: "Kühlungs-Check", columns: ["Messwert", "Wert"], rows: coolingRows(cooling).map((r) => [r.label, r.value]) });
    section.notes!.push(`Kühlungs-Check: ${cooling.explain}`);
  } else {
    section.notes!.push("Kühlungs-Check: noch nie durchgeführt (läuft nur auf ausdrücklichen Klick).");
  }
  return section;
}

function explainAndSteps(f: Finding): string {
  const parts = [f.explain];
  if (f.details.length) parts.push(f.details.join("; "));
  if (f.steps.length && f.status !== "good") parts.push(`Was tun: ${f.steps.join(" · ")}`);
  return parts.filter(Boolean).join(" – ");
}
