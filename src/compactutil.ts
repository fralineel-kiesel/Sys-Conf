// Kompaktmodus (Etappe 7): reine Logik ohne DOM – von Node getestet (scripts/stage7.test.ts).
//
// Es gibt zwei kleine Ansichten im selben Fenster: „Netz“ (Adapter + Live-Ping, wie bisher)
// und „Temps“ (CPU, Grafik, wärmstes Laufwerk). Welche beim Einschalten kommt, hängt vom
// offenen Modul ab: Temps → Temperaturen, sonst Netz.
//
// Wichtig: Es misst immer höchstens EINE Ansicht, und nur, wenn das Fenster sichtbar ist.
// Netz-Ping und Temperaturmessung laufen nie gleichzeitig (compactPollers).
import type { DriveTemp, GpuBlock, TempReading, TempsSnapshot } from "./temptypes";

export type CompactKind = "net" | "temps";

/** Ansicht beim Einschalten: Temps → Temperaturen, alles andere → Netz. */
export function compactKindFor(module: string | null | undefined): CompactKind {
  return module === "temps" ? "temps" : "net";
}

/** Der Toolbar-Knopf „Kompakt“ steht nur in Modulen mit eigener Kompaktansicht. */
export function hasCompactButton(module: string | null | undefined): boolean {
  return module === "net" || module === "temps";
}

/**
 * Fenstergrösse je Ansicht in logischen Pixeln (skaliert also mit 125/150/175 %).
 * Gespiegelt in src-tauri/src/desktop.rs (`compact_size`) – ein Test vergleicht beide.
 * Temps braucht etwas mehr Höhe: drei Zeilen mit grosser Zahl + Umschalter.
 */
export const COMPACT_SIZE: Record<CompactKind, { w: number; h: number }> = {
  net: { w: 380, h: 260 },
  temps: { w: 380, h: 280 },
};

/**
 * Wer darf gerade messen? Nie beide, nie im versteckten oder minimierten Fenster.
 * `hidden` = document.hidden (WebView2 meldet so „minimiert“ bzw. „verdeckt“).
 */
export function compactPollers(s: { compactOn: boolean; kind: CompactKind; hidden: boolean }): { net: boolean; temps: boolean } {
  const live = s.compactOn && !s.hidden;
  return { net: live && s.kind === "net", temps: live && s.kind === "temps" };
}

// ---------------------------------------------------------------------------
// Was zeigt die Temps-Ansicht? CPU, Grafik, wärmstes Laufwerk
// ---------------------------------------------------------------------------

/** Kurze Gründe, wenn ein Wert fehlt (passen in die schmale Zeile). */
export const REASON_PAWNIO = "PawnIO fehlt";
export const REASON_ADMIN = "nur mit Adminrechten";
export const REASON_IGPU = "iGPU teilt Sensor mit CPU";
export const REASON_NO_GPU = "keine Grafik gefunden";
export const REASON_NO_DRIVE = "kein Laufwerk meldet eine Temperatur";
export const REASON_NA = "nicht verfügbar";

export interface CompactTemp {
  /** Schlüssel des Verlaufs (sensorKey) – gleich wie auf der Seite Temps, damit der Verlauf weiterläuft */
  key: string | null;
  label: string;
  /** Unterzeile (Modell, Name der Grafik) */
  sub: string | null;
  reading: TempReading | null;
  /** Kurzer Grund, wenn `reading` fehlt */
  reason: string | null;
  /** Langer Grund für den Tooltip */
  detail: string | null;
  /** Knopf zur normalen Ansicht anbieten (z. B. PawnIO installieren geht nur dort) */
  needsPage: boolean;
}

const naWhy = (v: { s: string; why?: string }): string => (v.s === "na" && v.why ? v.why : v.s === "admin" ? REASON_ADMIN : REASON_NA);

/** CPU: Wert, sonst „PawnIO fehlt“ / „nur mit Adminrechten“ / Grund des Backends. */
export function compactCpu(s: TempsSnapshot | null): CompactTemp {
  const base = { key: "cpu", label: "CPU", sub: null, reading: null, reason: null, detail: null, needsPage: false };
  const c = s?.cpu;
  if (!c) return { ...base, reason: "…" };
  if (c.temp.s === "ok") return { ...base, reading: c.temp.v };
  if (c.needsDriver) return { ...base, reason: REASON_PAWNIO, detail: "Die CPU-Temperatur braucht die optionale Komponente PawnIO. Installieren lässt sie sich in der normalen Ansicht (Temps).", needsPage: true };
  if (c.temp.s === "admin") return { ...base, reason: REASON_ADMIN, detail: "PawnIO ist bereit, Sys-Conf läuft aber ohne Adminrechte.", needsPage: true };
  const why = naWhy(c.temp);
  return { ...base, reason: why.length > 34 ? REASON_NA : why, detail: why };
}

/**
 * Grafik: bevorzugt eine eigene Grafikkarte mit Temperatur, sonst irgendeine mit Temperatur.
 * Meldet nur integrierte Grafik keine Temperatur → „iGPU teilt Sensor mit CPU“.
 */
export function compactGpu(s: TempsSnapshot | null): CompactTemp {
  const base = { key: null as string | null, label: "Grafik", sub: null as string | null, reading: null, reason: null as string | null, detail: null as string | null, needsPage: false };
  const v = s?.gpus;
  if (!v) return { ...base, reason: "…" };
  if (v.s !== "ok") return { ...base, reason: REASON_NA, detail: naWhy(v) };
  const list = v.v.map((g, i) => ({ g, i }));
  if (!list.length) return { ...base, reason: REASON_NO_GPU };
  const withTemp = list.filter((x) => x.g.temp.s === "ok");
  const pick = withTemp.find((x) => !x.g.integrated) ?? withTemp[0];
  if (pick && pick.g.temp.s === "ok") {
    return { ...base, key: `gpu:${pick.i}:${pick.g.name}`, sub: pick.g.name, reading: pick.g.temp.v };
  }
  const first = list.find((x) => !x.g.integrated) ?? list[0];
  if (list.every((x) => x.g.integrated)) {
    return { ...base, sub: first.g.name, reason: REASON_IGPU, detail: "Integrierte Grafik sitzt im Prozessor und meldet meist keine eigene Temperatur – massgebend ist die CPU-Temperatur." };
  }
  return { ...base, sub: first.g.name, reason: gpuReason(first.g), detail: naWhy(first.g.temp) };
}

const gpuReason = (g: GpuBlock): string => (g.temp.s === "admin" ? REASON_ADMIN : REASON_NA);

/** Wärmstes Laufwerk (höchster Wert); Gleichstand → kleinere Nummer. */
export function compactDrive(s: TempsSnapshot | null): CompactTemp {
  const base = { key: null as string | null, label: "Laufwerk", sub: null as string | null, reading: null as TempReading | null, reason: null as string | null, detail: null as string | null, needsPage: false };
  const v = s?.drives;
  if (!v) return { ...base, reason: "…" };
  if (v.s !== "ok") return { ...base, reason: REASON_NA, detail: naWhy(v) };
  let best: DriveTemp | null = null;
  for (const d of v.v) {
    if (d.temp.s !== "ok") continue;
    if (!best || best.temp.s !== "ok" || d.temp.v.value > best.temp.v.value) best = d;
  }
  if (!best || best.temp.s !== "ok") return { ...base, reason: REASON_NO_DRIVE, detail: v.v.length ? "Die Laufwerke melden Windows keine Temperatur (z. B. USB-Gehäuse)." : "Keine Laufwerke gefunden." };
  const model = best.model.s === "ok" ? best.model.v : `Laufwerk ${best.index}`;
  return { ...base, key: `drive:${best.index}`, label: v.v.length > 1 ? "Laufwerk (wärmstes)" : "Laufwerk", sub: model, reading: best.temp.v };
}

/** Farbe + Wort nur bei „warm“ und „heiss“ – im Normalbereich bleibt die Zeile ruhig. */
export function compactLevel(r: TempReading | null): { kind: "plain" | "warn" | "err"; word: string | null } {
  if (!r || r.level === "ok") return { kind: "plain", word: null };
  return r.level === "warm" ? { kind: "warn", word: "warm" } : { kind: "err", word: "heiss" };
}
