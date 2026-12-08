// Reine Logik der Übersicht (Etappe 6) – ohne DOM, von Node getestet (scripts/stage6.test.ts).
// views/overview.ts zeichnet nur, was hier entschieden wird: Anordnung der Karten, Zeilen der
// Karte „Letzte Checks“, Temperaturbalken, SMART-Status und Kopfzeile.
import { countable, sortFindings } from "./checksutil.ts";
import type { CheckStatus, Finding } from "./checktypes.ts";
import { fmtDateTime } from "./format.ts";
import type { Val } from "./infotypes";
import type { SmartDetails, TempLevel } from "./temptypes";
import { fmtTb } from "./tempsutil.ts";
import type { WindowsVersion } from "./types";

// ---- Anordnung der Karten -------------------------------------------------------------

/**
 * Ab dieser Inhaltsbreite (CSS-Pixel bei Schriftgrösse 12) hat die Übersicht vier Spalten,
 * darunter drei. Skaliert mit der Schriftgrösse (Strg +/−), wie alle Grössen in rem.
 * Die übrigen Layoutwerte stehen als Variablen in :root (styles.css).
 */
export const DASH_FOUR_COLS_MIN = 1120;

export type DashCard = "system" | "temps" | "net" | "storage" | "battery" | "checks" | "perf";

/** Spaltenzahl aus der Breite des Inhaltscontainers. `fsPx` = Grundschrift (12 = Standard). */
export function dashColumns(widthPx: number, fsPx = 12): 3 | 4 {
  return widthPx >= (DASH_FOUR_COLS_MIN * fsPx) / 12 ? 4 : 3;
}

/**
 * Raster der Übersicht als grid-template-areas (eine Zeichenkette pro Zeile).
 * 4 Spalten: System · Temperaturen · Netzwerk · Speicher / Akku · Checks (2 breit) · Leistung –
 *            ohne Akku: Leistung · Checks (3 breit).
 * 3 Spalten: System · Temperaturen · Netzwerk / Speicher · Akku · Checks / Leistung flach über
 *            die ganze Breite – ohne Akku: Speicher · Checks (2 breit).
 * Nie ein Loch: jede Zeile ist voll.
 */
export function dashAreas(cols: 3 | 4, hasBattery: boolean): string[] {
  if (cols === 4) {
    return hasBattery
      ? ["system temps net storage", "battery checks checks perf"]
      : ["system temps net storage", "perf checks checks checks"];
  }
  return hasBattery
    ? ["system temps net", "storage battery checks", "perf perf perf"]
    : ["system temps net", "storage checks checks", "perf perf perf"];
}

/** Ist die Leistungskarte die flache Zeile über die ganze Breite (Werte nebeneinander)? */
export function perfIsFlat(cols: 3 | 4): boolean {
  return cols === 3;
}

// ---- Kopf --------------------------------------------------------------------------------

/** "Windows 11 Pro 24H2" (ohne Build – der steht im Tooltip). */
export function windowsShort(w: WindowsVersion | null): string {
  if (!w) return "Windows-Version wird ermittelt …";
  return w.name + (w.displayVersion ? ` ${w.displayVersion}` : "");
}

/** Tooltip zur Windows-Version: "Build 26100.2605" */
export function windowsBuild(w: WindowsVersion | null): string {
  if (!w) return "";
  return `Build ${w.ubr ? `${w.build}.${w.ubr}` : w.build}`;
}

// ---- Temperaturen -------------------------------------------------------------------------

export interface TempBar {
  /** Breite 0..1 = Grad als Prozent, höchstens 100 */
  fraction: number;
  /** Farbe: undefined = normal (blau), sonst orange/rot */
  kind?: "warn" | "err";
}

/** Balken unter einer Temperatur; null = kein Wert (dann kein Balken). */
export function tempBar(r: { value: number; level: TempLevel } | null | undefined): TempBar | null {
  if (!r || !Number.isFinite(r.value)) return null;
  const fraction = Math.max(0, Math.min(1, r.value / 100));
  const kind = r.level === "hot" ? "err" : r.level === "warm" ? "warn" : undefined;
  return kind ? { fraction, kind } : { fraction };
}

/** Wort beim Wert – nur bei „warm“/„heiss“ (normal braucht kein Wort). */
export function tempWord(level: TempLevel): string | null {
  return level === "hot" ? "heiss" : level === "warm" ? "warm" : null;
}

/** "14:30" – Uhrzeit einer Messung */
export function fmtClockTime(d: Date): string {
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

// ---- Speicher: SMART-Status und „Geschrieben“ ---------------------------------------------

export interface SmartStatus {
  kind: "ok" | "warn" | "err" | "off";
  text: string;
  /** Tooltip: Grund bzw. die Auffälligkeiten */
  title: string;
}

/** SMART-Status in einem Wort, gleiche Urteile wie Checks (smart::worst_mark). */
export function smartStatus(v: Val<SmartDetails> | null | undefined): SmartStatus {
  if (!v) return { kind: "off", text: "wird gelesen …", title: "" };
  if (v.s === "admin") return { kind: "off", text: "Adminrechte nötig", title: "SATA-Laufwerke geben SMART-Werte nur mit Administratorrechten heraus." };
  if (v.s === "empty") return { kind: "off", text: "nicht verfügbar", title: "Das Laufwerk meldet keine SMART-Werte." };
  if (v.s === "na") return { kind: "off", text: "nicht verfügbar", title: v.why };
  const marks = v.v.marks;
  if (marks.some((m) => m.level === "err")) return { kind: "err", text: "Fehler gemeldet", title: marks.map((m) => m.text).join(" ") };
  if (marks.length) return { kind: "warn", text: "Verschleiss erkannt", title: marks.map((m) => m.text).join(" ") };
  return { kind: "ok", text: "Gut", title: "Die SMART-Werte des Laufwerks zeigen keine Auffälligkeiten." };
}

/** „Geschrieben“ in TB – nur NVMe meldet das verlässlich; null = Zeile entfällt. */
export function writtenText(v: Val<SmartDetails> | null | undefined): string | null {
  if (!v || v.s !== "ok") return null;
  const b = v.v.nvme?.dataWrittenBytes;
  return typeof b === "number" && Number.isFinite(b) ? fmtTb(b) : null;
}

// ---- Letzte Checks --------------------------------------------------------------------------

/** Höchstens so viele Probleme/Hinweise stehen einzeln in der Karte. */
export const CHECK_LINES_MAX = 3;

export interface CheckLine {
  kind: "ok" | "warn" | "err" | "off";
  text: string;
  title?: string;
}

const KIND: Record<CheckStatus, CheckLine["kind"]> = { problem: "err", hint: "warn", good: "ok", unknown: "off" };

/** Klartext einer Zeile: Titel, kurzer Wert in Klammern (wie „Neustart ausstehend (Update)“).
 *  Werte mit eigener Klammer oder blosse Ja/Nein-Werte bleiben weg (voller Text im Tooltip). */
function findingText(f: Finding): string {
  const v = f.value.trim();
  if (!v || v.length > 24 || /[()]/.test(v) || /^(ja|nein)\b/i.test(v)) return f.title;
  return `${f.title} (${v})`;
}

/**
 * Zeilen der Karte „Letzte Checks“ (höchstens `max` + 1 Zeilen, damit die Karte nie überläuft):
 * zuerst Probleme, dann Hinweise – zusammen höchstens `max` Zeilen; passen nicht alle, wird die
 * letzte zu „N weitere Punkte“. Dann EINE Zeile „N weitere bestanden“ (+ „· N nicht prüfbar“,
 * nur wenn es welche gibt). Zählung wie im Modul Checks (Windows-11-Regel: countable).
 */
export function checkLines(findings: Finding[], isWin11: boolean, max = CHECK_LINES_MAX): CheckLine[] {
  const list = sortFindings(countable(findings, isWin11));
  const issues = list.filter((f) => f.status === "problem" || f.status === "hint");
  const good = list.filter((f) => f.status === "good").length;
  const unknown = list.filter((f) => f.status === "unknown").length;
  const shown = issues.length > max ? issues.slice(0, max - 1) : issues;
  const lines: CheckLine[] = shown.map((f) => ({ kind: KIND[f.status], text: findingText(f), title: `${f.title}: ${f.value} – ${f.explain}` }));
  const hidden = issues.slice(shown.length);
  if (hidden.length) {
    const problems = hidden.filter((f) => f.status === "problem").length;
    const n = hidden.length;
    // nur Probleme → „Probleme“, nur Hinweise → „Hinweise“, gemischt → „Punkte“
    const word = problems === n ? (n === 1 ? "Problem" : "Probleme") : problems === 0 ? (n === 1 ? "Hinweis" : "Hinweise") : "Punkte";
    lines.push({ kind: problems ? "err" : "warn", text: `${n} weitere ${word}`, title: hidden.map((f) => f.title).join(", ") });
  }
  const unk = unknown ? ` · ${unknown} nicht prüfbar` : "";
  if (good) lines.push({ kind: "ok", text: `${good} ${issues.length ? "weitere " : ""}bestanden${unk}` });
  else if (unknown) lines.push({ kind: "off", text: `${unknown} nicht prüfbar` });
  return lines;
}

/** Zeitpunkt im Kartenkopf: „heute, 14:02“ / „gestern, 08:54“ / „07.12.2026, 08:54“. */
export function checksWhen(unix: number, now: Date = new Date()): string {
  const d = new Date(unix * 1000);
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(now) - day(d)) / 86_400_000);
  if (diff === 0) return `heute, ${fmtClockTime(d)}`;
  if (diff === 1) return `gestern, ${fmtClockTime(d)}`;
  return fmtDateTime(d);
}
