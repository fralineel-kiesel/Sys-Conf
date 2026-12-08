// Reine Logik des Moduls „Infos“ (ohne DOM) – von Node getestet (scripts/infos.test.ts).
// Views und Bericht-Export benutzen dieselben Funktionen, damit die Texte überall gleich sind.
import { fmtMb, fmtMhz } from "./format.ts";
import type { Cpu, DiskHealth, DiskKind, MemModule, Program, RegionInfo, Tpm, Val } from "./infotypes";
import type { WindowsVersion } from "./types";

/** "Windows 11 Pro 24H2 · Build 26100.2605" */
export function windowsLabel(w: WindowsVersion | null): string {
  if (!w) return "Windows-Version wird ermittelt …";
  const build = w.ubr ? `${w.build}.${w.ubr}` : String(w.build);
  return [w.name + (w.displayVersion ? ` ${w.displayVersion}` : ""), `Build ${build}`].join(" · ");
}

// ---- Zustand eines Werts ------------------------------------------------------

export const NA_TEXT = "nicht verfügbar";
export const EMPTY_TEXT = "nicht hinterlegt";
export const EMPTY_TIP = "Der Hersteller hat hier nichts eingetragen";
export const ADMIN_TEXT = "nur mit Adminrechten";

/** Wert, falls vorhanden. */
export function ok<T>(v: Val<T> | null | undefined): T | undefined {
  return v && v.s === "ok" ? v.v : undefined;
}

/** Text für Anzeige und Bericht – nie leer: fehlende Werte heissen „nicht verfügbar“ usw. */
export function valText<T>(v: Val<T> | null | undefined, fmt: (x: T) => string = String): string {
  if (!v) return NA_TEXT;
  switch (v.s) {
    case "ok": {
      const t = fmt(v.v);
      return t.trim() ? t : NA_TEXT;
    }
    case "empty":
      return EMPTY_TEXT;
    case "admin":
      return ADMIN_TEXT;
    default:
      return NA_TEXT;
  }
}

/** Tooltip: Grund bzw. Rohtext des Herstellers. */
export function valTip<T>(v: Val<T> | null | undefined): string {
  if (!v) return "";
  if (v.s === "na") return v.why;
  if (v.s === "empty") return v.raw ? `${EMPTY_TIP} (eingetragen: „${v.raw}“)` : EMPTY_TIP;
  if (v.s === "admin") return "Dieser Wert lässt sich nur mit Administratorrechten auslesen.";
  return "";
}

// ---- Einordnungen (Schwellen als Konstanten – spätere Checks nutzen dieselben) ----

/** Volume-Belegung: ab 90 % gelb, ab 95 % rot */
export const USAGE_WARN = 0.9;
export const USAGE_CRIT = 0.95;

/** Belegung in ganzen Prozent – abgerundet, damit Zahl und Farbe zusammenpassen (94.9 % = „94 %“, gelb). */
export function usagePercent(fraction: number): number {
  return Math.floor(fraction * 100 + 1e-9);
}

/** "HP" + "HP EliteDesk 805" → "HP EliteDesk 805" (Hersteller nicht doppelt) */
export function deviceName(manufacturer: string | undefined, model: string | undefined): string {
  if (!model) return manufacturer ?? "";
  if (!manufacturer || model.toLowerCase().startsWith(manufacturer.toLowerCase())) return model;
  return `${manufacturer} ${model}`;
}

export function usageKind(fraction: number): "ok" | "warn" | "err" {
  if (fraction >= USAGE_CRIT) return "err";
  if (fraction >= USAGE_WARN) return "warn";
  return "ok";
}

/** Akkuzustand: ab 80 % gut, 60–80 % verschlissen, darunter stark verschlissen */
export const BATTERY_GOOD = 80;
export const BATTERY_WORN = 60;

export function batteryRating(percent: number): { kind: "ok" | "warn" | "err"; label: string; sentence: string } {
  if (percent >= BATTERY_GOOD) return { kind: "ok", label: "Gut", sentence: "Der Akku hat noch den grössten Teil seiner ursprünglichen Kapazität." };
  if (percent >= BATTERY_WORN)
    return { kind: "warn", label: "Verschlissen", sentence: "Der Akku hat merklich an Kapazität verloren – die Laufzeit ist kürzer als neu." };
  return { kind: "err", label: "Stark verschlissen", sentence: "Der Akku hat viel Kapazität verloren – ein Austausch lohnt sich." };
}

// ---- Texte für einzelne Werte ----------------------------------------------------

export function activationLabel(code: string): { text: string; kind: "ok" | "warn" | "err" | "off" } {
  switch (code) {
    case "activated":
      return { text: "Aktiviert", kind: "ok" };
    case "notification":
      return { text: "Benachrichtigung (nicht aktiviert)", kind: "err" };
    case "grace":
      return { text: "Nicht aktiviert (Kulanzzeit)", kind: "warn" };
    case "notActivated":
      return { text: "Nicht aktiviert", kind: "err" };
    default:
      return { text: "Unbekannt", kind: "off" };
  }
}

export function secureBootLabel(code: string): { text: string; kind: "ok" | "warn" | "off" } {
  if (code === "on") return { text: "An", kind: "ok" };
  if (code === "off") return { text: "Aus", kind: "warn" };
  return { text: "Nicht unterstützt", kind: "off" };
}

export function tpmLabel(t: Tpm): { text: string; kind: "ok" | "warn" | "off" } {
  if (!t.present) return { text: "Nicht vorhanden", kind: "off" };
  const v = t.version ? `TPM ${t.version}` : "TPM";
  return t.ready ? { text: `${v}, bereit`, kind: "ok" } : { text: `${v}, nicht bereit`, kind: "warn" };
}

export function virtualizationLabel(code: string): string {
  if (code === "on") return "Aktiviert";
  if (code === "hypervisor") return "Aktiviert (Hypervisor läuft)";
  return "Deaktiviert";
}

export function joinLabel(type: string): string {
  if (type === "domain") return "Domäne";
  if (type === "workgroup") return "Arbeitsgruppe";
  if (type === "entra") return "Entra ID (Azure AD)";
  if (type === "hybrid") return "Domäne + Entra ID";
  return "Keine (nicht verbunden)";
}

/**
 * Tastatur: aktives Layout zuerst, danach die übrigen installierten (ohne Doppel).
 * Ist das aktive unbekannt, gilt das erste installierte (Standard) als „aktiv“ nicht – dann
 * steht nur die Liste da.
 */
export function keyboardParts(r: Pick<RegionInfo, "keyboards" | "keyboardActive">): { active: string | null; others: string[] } {
  const installed = r.keyboards.s === "ok" ? r.keyboards.v : [];
  const active = r.keyboardActive?.s === "ok" ? r.keyboardActive.v : null;
  return { active, others: installed.filter((k) => k !== active) };
}

/** Eine Zeile für Bericht/Text: "Deutsch (Schweiz) (aktiv); installiert: Französisch (Schweiz)" */
export function keyboardText(r: Pick<RegionInfo, "keyboards" | "keyboardActive">): string {
  const { active, others } = keyboardParts(r);
  if (!active) return valText(r.keyboards, (k) => k.join(", "));
  return others.length ? `${active} (aktiv); weitere: ${others.join(", ")}` : active;
}

const DISK_KINDS: Record<DiskKind, string> = {
  "nvme-ssd": "NVMe-SSD",
  "sata-ssd": "SATA-SSD",
  ssd: "SSD",
  hdd: "HDD (Festplatte)",
  usb: "USB",
  sd: "SD/eMMC",
  virtual: "Virtuell",
  unknown: "unbekannt",
};

export function diskKindLabel(k: DiskKind): string {
  return DISK_KINDS[k] ?? "unbekannt";
}

export function healthLabel(h: DiskHealth["health"] | undefined): { text: string; kind: "ok" | "warn" | "err" | "off" } {
  switch (h) {
    case "healthy":
      return { text: "Gesund", kind: "ok" };
    case "warning":
      return { text: "Warnung", kind: "warn" };
    case "unhealthy":
      return { text: "Fehlerhaft", kind: "err" };
    default:
      return { text: "unbekannt", kind: "off" };
  }
}

/** "10 Kerne (2 P + 8 E), 12 Threads" */
export function coresText(cpu: Cpu): string {
  const c = ok(cpu.cores);
  const t = ok(cpu.threads);
  if (c === undefined) return valText(cpu.cores);
  const hybrid = cpu.pCores !== null && cpu.eCores !== null ? ` (${cpu.pCores} P + ${cpu.eCores} E)` : "";
  const threads = t !== undefined ? `, ${t} Threads` : "";
  return `${c} ${c === 1 ? "Kern" : "Kerne"}${hybrid}${threads}`;
}

/** "L2 10 MB · L3 12 MB" */
export function cacheText(cpu: Cpu): string {
  const parts = [ok(cpu.l2Kb) ? `L2 ${fmtMb(ok(cpu.l2Kb)! / 1024)}` : null, ok(cpu.l3Kb) ? `L3 ${fmtMb(ok(cpu.l3Kb)! / 1024)}` : null];
  const t = parts.filter(Boolean).join(" · ");
  return t || valText(cpu.l3Kb);
}

export function baseClockText(cpu: Cpu): string {
  return valText(cpu.baseMhz, fmtMhz);
}

/** Anzeige, wenn laut SMBIOS ALLER Speicher fest verbaut ist (keine Steckplätze). */
export const MEMORY_SOLDERED_TEXT = "fest verbaut, nicht erweiterbar";

/**
 * „1 von 2 belegt“ (+ „1 verlötet“), null = keine Riegel bekannt.
 * Ist laut SMBIOS jeder Eintrag belegt UND fest verbaut (z. B. LPDDR im Prozessorgehäuse wie bei
 * Core Ultra 200V), gibt es keine Steckplätze – dann „fest verbaut, nicht erweiterbar“ ohne Zählung.
 * Gemischte oder unklare Fälle behalten die Zählung.
 */
export function slotsText(modules: MemModule[] | undefined): string | null {
  if (!modules || modules.length === 0) return null;
  const used = modules.filter((m) => m.sizeMb > 0);
  const soldered = used.filter((m) => m.soldered).length;
  const base = `${used.length} von ${modules.length} belegt`;
  if (soldered === used.length && used.length > 0 && used.length === modules.length) return MEMORY_SOLDERED_TEXT;
  if (soldered > 0) return `${base} (${soldered} verlötet)`;
  return base;
}

/** Häufigster Speichertyp der belegten Riegel, z. B. "DDR4" */
export function memoryTypeOf(modules: MemModule[] | undefined): string | null {
  const kinds = (modules ?? []).filter((m) => m.sizeMb > 0 && m.kind).map((m) => m.kind!);
  return kinds.length ? kinds.sort((a, b) => kinds.filter((x) => x === b).length - kinds.filter((x) => x === a).length)[0] : null;
}

/** "3200 MT/s (max. 4800)" – technische Kennzahl, darum ohne Tausendertrenner */
export function speedText(m: MemModule): string {
  const conf = m.configuredSpeed ?? m.speed;
  if (!conf) return NA_TEXT;
  const max = m.speed && m.speed !== conf ? ` (max. ${m.speed})` : "";
  return `${conf} MT/s${max}`;
}

// ---- Softwareliste --------------------------------------------------------------

/** Höchstens so viele Zeilen anzeigen (sonst wird die Seite träge, wie bei Verbindungen) */
export const SOFTWARE_MAX_ROWS = 500;

export type SoftwareSortKey = "name" | "version" | "publisher" | "date" | "source";

/** Live-Filter über Name, Version und Hersteller (ohne Gross/Klein). */
export function filterPrograms(list: Program[], text: string, showHidden: boolean): Program[] {
  const q = text.trim().toLowerCase();
  return list.filter(
    (p) =>
      (showHidden || !p.hidden) &&
      (!q || [p.name, p.version ?? "", p.publisher ?? ""].some((f) => f.toLowerCase().includes(q))),
  );
}

/** Sortieren; leere Werte stehen immer am Ende. */
export function sortPrograms(list: Program[], key: SoftwareSortKey, dir: "asc" | "desc"): Program[] {
  const get = (p: Program): string => {
    switch (key) {
      case "version":
        return p.version ?? "";
      case "publisher":
        return p.publisher ?? "";
      case "date":
        return p.installDate ?? "";
      case "source":
        return p.source;
      default:
        return p.name;
    }
  };
  const sign = dir === "asc" ? 1 : -1;
  return [...list].sort((a, b) => {
    const x = get(a);
    const y = get(b);
    if (!x && y) return 1;
    if (x && !y) return -1;
    // numeric: "10.2" nach "9.1" (Versionsnummern)
    return sign * x.localeCompare(y, "de", { numeric: true, sensitivity: "base" }) || a.name.localeCompare(b.name, "de");
  });
}

export function sourceLabel(s: Program["source"]): string {
  return s === "user" ? "aktueller Benutzer" : "alle Benutzer";
}

// ---- Zeitlimit für langsame Abfragen (Etappe 6) ----------------------------------

/**
 * Zeitlimit der Laufwerks-Gesundheit im Frontend. Das Backend bricht PowerShell nach 20 s ab;
 * dieses Limit ist das Sicherheitsnetz darüber, damit „wird geprüft …“ IMMER endet –
 * mit Ergebnis oder „nicht verfügbar“ und Grund.
 */
export const HEALTH_TIMEOUT_MS = 30_000;
export const TIMEOUT_TEXT = "Zeitüberschreitung bei der Abfrage.";

/** Promise mit Zeitlimit: nach `ms` wird mit `why` abgelehnt (die ursprüngliche Antwort zählt dann nicht mehr). */
export function withTimeout<T>(p: Promise<T>, ms: number, why: string = TIMEOUT_TEXT): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(why), ms);
    p.then(
      (v) => {
        clearTimeout(timer);
        resolve(v);
      },
      (e) => {
        clearTimeout(timer);
        reject(e);
      },
    );
  });
}
