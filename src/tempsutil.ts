// Reine Logik des Moduls „Temps“ (ohne DOM) – von Node getestet (scripts/temps.test.ts).
// Views, Übersicht und Bericht benutzen dieselben Funktionen, damit Texte und Farben
// überall gleich sind.
import { fmtNumber } from "./format.ts";
import type { NvmeHealth, PawnioProgress, PawnioState, TempLevel } from "./temptypes";

// ---------------------------------------------------------------------------
// Schwellen – zentrale Quelle ist src-tauri/src/temps.rs (das Backend ordnet ein).
// Hier nur gespiegelt für Texte/Mock; ein Test vergleicht beide Dateien.
// Etappe 3 (Checks) benutzt dieselben Werte.
// ---------------------------------------------------------------------------
export const CPU_WARM_C = 80;
export const CPU_HOT_C = 90;
export const GPU_WARM_C = 80;
export const GPU_HOT_C = 90;
export const SSD_WARM_C = 65;
export const SSD_HOT_C = 75;
export const HDD_WARM_C = 45;
export const HDD_HOT_C = 55;

/** Wie temps.rs `level`: verglichen wird der gerundete Wert (Farbe passt zur Zahl). */
export function levelOf(value: number, warm: number, hot: number): TempLevel {
  const v = Math.round(value);
  return v >= hot ? "hot" : v >= warm ? "warm" : "ok";
}

/** Text neben der Farbe – Farbe allein reicht nicht (Farbsehschwäche). */
export function levelLabel(level: TempLevel): string {
  return level === "hot" ? "heiss" : level === "warm" ? "warm" : "normal";
}

/** Status-Punkt/Text-Farbe der Bausteine (grün/gelb/rot). */
export function levelKind(level: TempLevel): "ok" | "warn" | "err" {
  return level === "hot" ? "err" : level === "warm" ? "warn" : "ok";
}

/** 47.4 → "47 °C" (immer ganze Zahlen) */
export function fmtTemp(c: number): string {
  return Number.isFinite(c) ? `${fmtNumber(Math.round(c))} °C` : "–";
}

/** Tooltip zu den Schwellen. */
export function limitsText(l: { warm: number; hot: number; source: string }): string {
  const who = l.source === "device" ? "Schwellen vom Laufwerk gemeldet" : "Schwellen von Sys-Conf";
  return `${who}: warm ab ${fmtTemp(l.warm)}, heiss ab ${fmtTemp(l.hot)}`;
}

// ---------------------------------------------------------------------------
// Messrhythmus – gemessen wird NUR, solange die Seite Temps sichtbar ist.
// ---------------------------------------------------------------------------
/** CPU und Grafik: jede Sekunde */
export const CPU_GPU_INTERVAL_MS = 1000;
/** Weitere Sensoren (ACPI-Zonen): alle 2 Sekunden */
export const ZONE_INTERVAL_MS = 2000;
/** Laufwerke: alle 5 Sekunden (IOCTL weckt manche Platten – nicht öfter) */
export const DRIVE_INTERVAL_MS = 5000;
/** Länge des Verlaufs (Sparkline) */
export const HISTORY_MS = 60_000;

export type Group = "cpu" | "gpu" | "zones" | "drives";
const INTERVALS: Record<Group, number> = { cpu: CPU_GPU_INTERVAL_MS, gpu: CPU_GPU_INTERVAL_MS, zones: ZONE_INTERVAL_MS, drives: DRIVE_INTERVAL_MS };

/**
 * Welche Gruppen sind fällig? `last` = Zeitpunkt der letzten Messung je Gruppe.
 * 100 ms Toleranz, damit ein leicht verspäteter Takt nicht eine ganze Runde verliert.
 */
export function dueGroups(now: number, last: Partial<Record<Group, number>>, enabled: Group[]): Group[] {
  return enabled.filter((g) => {
    const t = last[g];
    return t === undefined || now - t >= INTERVALS[g] - 100;
  });
}

// ---------------------------------------------------------------------------
// Verlauf und Min/Max
// ---------------------------------------------------------------------------
export interface Sample {
  /** ms (Date.now()) */
  t: number;
  /** null = Lücke (kein Wert, Pause) */
  v: number | null;
}

export interface History {
  add(t: number, v: number | null): void;
  /** Messpunkte der letzten `HISTORY_MS` (älteste zuerst) */
  samples(now: number): Sample[];
  /** seit dem Öffnen der Seite (nicht nur im Fenster) */
  min: number | null;
  max: number | null;
  last: number | null;
}

/** Ringpuffer nach Zeit. Min/Max laufen über die ganze Zeit seit dem Öffnen. */
export function createHistory(windowMs = HISTORY_MS): History {
  const buf: Sample[] = [];
  const h: History = {
    min: null,
    max: null,
    last: null,
    add(t, v) {
      const ok = v !== null && Number.isFinite(v);
      buf.push({ t, v: ok ? v : null });
      if (ok) {
        h.min = h.min === null ? v : Math.min(h.min, v);
        h.max = h.max === null ? v : Math.max(h.max, v);
        h.last = v;
      } else {
        h.last = null;
      }
      // Alte Punkte weg (einer davor bleibt, damit die Linie am linken Rand beginnt)
      while (buf.length > 2 && buf[1].t < t - windowMs) buf.shift();
    },
    samples(now) {
      return buf.filter((s, i) => s.t >= now - windowMs || (buf[i + 1] && buf[i + 1].t >= now - windowMs));
    },
  };
  return h;
}

/**
 * SVG-Pfad der Sparkline („M x y L x y …“). Y-Achse: Spanne der sichtbaren Werte, aber
 * mindestens `minSpan` °C – sonst sähe ein Zittern von 1 °C wie ein Absturz aus.
 * Lücken (null) unterbrechen die Linie. Keine Glättung.
 */
export function sparkPath(samples: Sample[], now: number, width: number, height: number, windowMs = HISTORY_MS, minSpan = 10): string {
  const vals = samples.map((s) => s.v).filter((v): v is number => v !== null);
  if (vals.length === 0) return "";
  let lo = Math.min(...vals);
  let hi = Math.max(...vals);
  if (hi - lo < minSpan) {
    const mid = (hi + lo) / 2;
    lo = mid - minSpan / 2;
    hi = mid + minSpan / 2;
  }
  const pad = 1.5; // Linie nicht am Rand abschneiden
  const x = (t: number) => Math.max(0, Math.min(width, width - ((now - t) / windowMs) * width));
  const y = (v: number) => pad + (1 - (v - lo) / (hi - lo)) * (height - 2 * pad);
  let d = "";
  let pen = false;
  for (const s of samples) {
    if (s.v === null) {
      pen = false;
      continue;
    }
    d += `${pen ? "L" : "M"}${x(s.t).toFixed(1)} ${y(s.v).toFixed(1)}`;
    pen = true;
  }
  return d;
}

// ---------------------------------------------------------------------------
// Formate für SMART
// ---------------------------------------------------------------------------

const plural = (n: number, one: string, many: string) => `${fmtNumber(n)} ${n === 1 ? one : many}`;

/**
 * Betriebsstunden → "1'234 h (51 Tage)" bzw. "13'500 h (1 Jahr 6 Monate)".
 * Unter einem Tag nur Stunden. Monate zu 30.44 Tagen (Mittel), Jahre zu 365.25 Tagen.
 */
export function fmtPowerOnHours(hours: number): string {
  if (!Number.isFinite(hours) || hours < 0) return "–";
  const h = Math.floor(hours);
  const base = `${fmtNumber(h)} h`;
  const HOURS_YEAR = 8766; // 365.25 Tage
  const HOURS_MONTH = HOURS_YEAR / 12; // 30.44 Tage
  const days = Math.floor(h / 24);
  if (days < 1) return base;
  if (h < HOURS_YEAR) return `${base} (${plural(days, "Tag", "Tage")})`;
  const years = Math.floor(h / HOURS_YEAR);
  const months = Math.floor((h - years * HOURS_YEAR) / HOURS_MONTH);
  const y = plural(years, "Jahr", "Jahre");
  return `${base} (${months > 0 ? `${y} ${plural(months, "Monat", "Monate")}` : y})`;
}

/** Bytes → "12.3 TB" (Dezimal-TB wie die Hersteller, eine Nachkommastelle). */
export function fmtTb(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "–";
  return `${fmtNumber(bytes / 1e12, 1)} TB`;
}

/** Verschleiss NVMe: „7 % verbraucht“ (kann laut Spezifikation über 100 gehen). */
export function fmtWear(percentUsed: number): string {
  return `${fmtNumber(percentUsed)} % verbraucht`;
}

/** Rohwert eines ATA-Attributs für die Tabelle. */
export function ataValueText(a: { value: number | null; unit: string; raw: number }): string {
  if (a.value === null) return `${fmtNumber(a.raw)} (roh, herstellerabhängig)`;
  if (a.unit === "h") return fmtPowerOnHours(a.value);
  if (a.unit === "°C") return fmtTemp(a.value);
  return fmtNumber(a.value);
}

// ---------------------------------------------------------------------------
// Schlüssel der Sensoren (Verlauf, Min/Max, Bericht)
// ---------------------------------------------------------------------------
export const sensorKey = {
  cpu: () => "cpu",
  gpu: (i: number, name: string) => `gpu:${i}:${name}`,
  drive: (index: number) => `drive:${index}`,
  zone: (name: string) => `zone:${name}`,
};

/** "ACPI-Zone _TZ.TZ00" */
export function zoneLabel(name: string): string {
  return `ACPI-Zone ${name}`;
}

/** Fester Hinweis zu den Thermalzonen (Seite und Bericht). */
export const ZONE_HINT = "Zuordnung und Genauigkeit legt der Hersteller fest; nicht jede Zone ist die CPU.";
/** Fester Hinweis zu Lüftern (Seite und Bericht). */
export const FAN_HINT = "Mainboard-Lüfter stellt Windows nicht bereit. Sys-Conf zeigt nur Grafikkarten-Lüfter, wo der Treiber sie meldet.";
/** CPU ohne Treiber (Seite, Übersicht, Bericht). */
/** PawnIO ist installiert, Sys-Conf läuft aber ohne Adminrechte (Hinweisfläche, Übersicht, Bericht). */
export const CPU_ADMIN_TITLE = "Für die CPU-Temperatur fehlen Adminrechte";
export const CPU_ADMIN_TEXT = "PawnIO ist installiert und bereit. Zum Auslesen muss Sys-Conf als Administrator laufen.";
/** Kurzform für die Übersicht */
export const CPU_ADMIN_SHORT = "Adminrechte nötig";

export const CPU_DRIVER_TEXT = "Die CPU-Temperatur stellt Windows nicht von sich aus bereit. Sys-Conf kann dafür die optionale Komponente PawnIO nutzen.";

/** Wärmste Zone (für „ungefähre Systemtemperatur“, wenn die CPU-Temperatur fehlt). */
export function warmestZone<T extends { value: number }>(zones: T[]): T | null {
  return zones.reduce<T | null>((a, z) => (!a || z.value > a.value ? z : a), null);
}

// ---------------------------------------------------------------------------
// SMART-Zeilen (Infos → Laufwerke und Bericht benutzen dieselben Texte)
// ---------------------------------------------------------------------------
export interface SmartRow {
  label: string;
  value: string;
  /** Hervorhebung (gelb/rot) */
  kind?: "warn" | "err";
}

/** NVMe-Gesundheitslog → Zeilen „Label: Wert“. Fehlende Werte → „nicht verfügbar“. */
export function nvmeRows(n: NvmeHealth): SmartRow[] {
  const NA = "nicht verfügbar";
  const num = (v: number | null) => (v === null ? NA : fmtNumber(v));
  const spare =
    n.availableSpare === null ? NA : `${fmtNumber(n.availableSpare)} %${n.spareThreshold !== null ? ` (Grenzwert ${fmtNumber(n.spareThreshold)} %)` : ""}`;
  const spareLow = n.availableSpare !== null && n.spareThreshold !== null && n.availableSpare < n.spareThreshold;
  return [
    { label: "Temperatur", value: n.temperatureC === null ? NA : fmtTemp(n.temperatureC) },
    { label: "Verschleiss", value: fmtWear(n.percentageUsed), kind: n.percentageUsed >= 100 ? "warn" : undefined },
    { label: "Reserve", value: spare, kind: spareLow ? "err" : undefined },
    { label: "Geschrieben", value: n.dataWrittenBytes === null ? NA : fmtTb(n.dataWrittenBytes) },
    { label: "Gelesen", value: n.dataReadBytes === null ? NA : fmtTb(n.dataReadBytes) },
    { label: "Betriebsstunden", value: n.powerOnHours === null ? NA : fmtPowerOnHours(n.powerOnHours) },
    { label: "Einschaltvorgänge", value: num(n.powerCycles) },
    { label: "Unsichere Abschaltungen", value: num(n.unsafeShutdowns) },
    { label: "Medienfehler", value: num(n.mediaErrors), kind: n.mediaErrors ? "warn" : undefined },
    {
      label: "Kritische Warnung",
      value: n.criticalWarning ? `ja – ${n.criticalWarnings.join(", ") || "unbekanntes Bit"}` : "nein",
      kind: n.criticalWarning ? "err" : undefined,
    },
  ];
}

// ---- PawnIO (rein, getestet) ---------------------------------------------------------

/** Wann zeigt die Seite Temps die PawnIO-Karte? Nur wenn es etwas zu sagen gibt –
 *  „nicht installiert“ und „nur mit Adminrechten“ erklärt schon die Prozessor-Karte,
 *  „bereit“ braucht keine Karte. */
export function pawnioCardRelevant(state: PawnioState): boolean {
  return state === "busy" || state === "reboot" || state === "error";
}

/** Zustand → Punkt + Wort. */
export function pawnioStateText(state: PawnioState): { kind: "ok" | "warn" | "err" | "off"; text: string } {
  switch (state) {
    case "ready":
      return { kind: "ok", text: "Bereit" };
    case "admin":
      return { kind: "warn", text: "Installiert – nur mit Adminrechten nutzbar" };
    case "reboot":
      return { kind: "warn", text: "Neustart nötig" };
    case "error":
      return { kind: "err", text: "Installiert, aber nicht nutzbar" };
    case "busy":
      return { kind: "warn", text: "Läuft gerade …" };
    default:
      return { kind: "off", text: "Nicht installiert" };
  }
}

const mb = (n: number) => fmtNumber(n / 1_000_000, 1);

/** Fortschritt → Text und Anteil (null = unbestimmt). */
export function pawnioPhaseText(p: PawnioProgress): { text: string; fraction: number | null } {
  switch (p.phase) {
    case "download":
      return p.total && p.total > 0
        ? { text: `Wird heruntergeladen … ${mb(p.done)} von ${mb(p.total)} MB`, fraction: Math.min(1, p.done / p.total) }
        : { text: `Wird heruntergeladen … ${mb(p.done)} MB`, fraction: null };
    case "verify":
      return { text: "Datei wird geprüft (Prüfsumme und Signatur) …", fraction: null };
    case "install":
      return { text: "Installer läuft – bitte die Abfrage von Windows bestätigen …", fraction: null };
    default:
      return { text: "Wird deinstalliert – bitte die Abfrage von Windows bestätigen …", fraction: null };
  }
}

/** Warnung vor dem Deinstallieren (Vorgabe). */
export const PAWNIO_SHARED_HINT = "Andere Programme (z. B. FanControl, HWiNFO-Varianten, LibreHardwareMonitor) können PawnIO ebenfalls nutzen.";
/** Hinweis im Installations-Dialog (Vorgabe). */
export const PAWNIO_COMPANY_HINT = "Auf Firmen-PCs vorher mit der IT abklären.";
