// Reparaturen im Modul Checks (Etappe 7) – Typen wie checks/repair.rs und reine, getestete Texte.
// Genau drei Reparaturen. Das Frontend schickt höchstens Häkchen, nie Pfade oder Argumente.

export type RepairId = "temp" | "firewall" | "sysfiles";

/** Befund → Reparatur (Spiegel von `FOR_FINDING` in repair.rs, Test vergleicht). */
export const FOR_FINDING: Record<string, RepairId> = { "free-space": "temp", firewall: "firewall", crashes: "sysfiles" };

export const REPAIRS: { id: RepairId; title: string; button: string; finding: string; text: string; admin: boolean }[] = [
  {
    id: "temp",
    title: "Temp-Dateien löschen",
    button: "Temp-Dateien löschen …",
    finding: "free-space",
    text: "Löscht Dateien im Temp-Ordner, die älter als 7 Tage sind. Mit Adminrechten zusätzlich im Temp-Ordner von Windows. Papierkorb nur auf Wunsch.",
    admin: false,
  },
  {
    id: "firewall",
    title: "Windows-Firewall einschalten",
    button: "Firewall einschalten …",
    finding: "firewall",
    text: "Schaltet ausgeschaltete Profile der Windows-Firewall ein. Ausschalten kann Sys-Conf nicht.",
    admin: true,
  },
  {
    id: "sysfiles",
    title: "Systemdateien prüfen und reparieren",
    button: "Systemdateien reparieren …",
    finding: "crashes",
    text: "Startet DISM (Komponentenspeicher reparieren) und danach SFC (Systemdateien prüfen). Dauert lange und braucht meist Internet.",
    admin: true,
  },
];

export function repairFor(findingId: string): RepairId | null {
  return FOR_FINDING[findingId] ?? null;
}

/** Knopf am Befund nur, wenn er nicht „gut“ ist (Hinweis oder Problem). */
export function offerAtFinding(f: { id: string; status: string }): RepairId | null {
  return f.status === "hint" || f.status === "problem" ? repairFor(f.id) : null;
}

// ---- A) Temp ------------------------------------------------------------------------------

export interface TempCount {
  files: number;
  bytes: number;
  truncated: boolean;
}
export interface TempRootView {
  id: "user" | "system";
  label: string;
  path: string;
  count: TempCount;
}
export interface TempPreview {
  roots: TempRootView[];
  recycle: { bytes: number; items: number } | null;
  account: string;
  otherAccount: boolean | null;
  admin: boolean;
}
export interface TempResult {
  deleted: { files: number; bytes: number; skipped: number };
  /** Rust `Option<Result<u64, String>>` → { Ok: n } | { Err: text } | null */
  recycle: { Ok: number } | { Err: string } | null;
  message: string;
}

export const TEMP_RULE = "Nur Dateien, die älter als 7 Tage sind. Ordnerverknüpfungen (Junctions, symbolische Links) werden nicht verfolgt, Dateien in Gebrauch übersprungen.";
export const TEMP_ACK = "Wird endgültig gelöscht (nicht in den Papierkorb)";

/** 1'234.5 MB – wie fmt_bytes in repair.rs */
export function fmtSize(b: number): string {
  const g = (v: number, d: number) => {
    const [i, f] = Math.abs(v).toFixed(d).split(".");
    return i.replace(/\B(?=(\d{3})+(?!\d))/g, "'") + (f ? `.${f}` : "");
  };
  if (b >= 1024 ** 3) return `${g(b / 1024 ** 3, 1)} GB`;
  if (b >= 1024 ** 2) return `${g(b / 1024 ** 2, 1)} MB`;
  return `${g(Math.ceil(b / 1024), 0)} KB`;
}

export function countText(c: TempCount): string {
  const n = c.files.toString().replace(/\B(?=(\d{3})+(?!\d))/g, "'");
  if (c.files === 0) return "keine alten Dateien";
  return `${c.truncated ? "mindestens " : ""}${n} ${c.files === 1 ? "Datei" : "Dateien"} · ${fmtSize(c.bytes)}`;
}

export function tempTotal(p: TempPreview): TempCount {
  return p.roots.reduce<TempCount>((a, r) => ({ files: a.files + r.count.files, bytes: a.bytes + r.count.bytes, truncated: a.truncated || r.count.truncated }), { files: 0, bytes: 0, truncated: false });
}

/** Hinweis, wenn Sys-Conf unter einem anderen Konto läuft: wessen Temp-Ordner es ist. */
export function tempAccountHint(p: TempPreview): string | null {
  if (p.otherAccount !== true) return null;
  return `Sys-Conf läuft unter dem Konto ${p.account || "eines Administrators"}. Aufgeräumt werden dessen Temp-Ordner und Papierkorb – nicht die des angemeldeten Kontos.`;
}

/** Darf „Löschen“ gedrückt werden? Pflicht-Häkchen + es gibt etwas zu tun. */
export function tempCanRun(p: TempPreview, ack: boolean, recycle: boolean): boolean {
  return ack && (tempTotal(p).files > 0 || (recycle && (p.recycle?.bytes ?? 0) > 0));
}

// ---- B) Firewall --------------------------------------------------------------------------

export type FwProfile = "domain" | "private" | "public";
export interface FwPlan {
  offer: boolean;
  enable: FwProfile[];
  reason: string | null;
  needsAdmin: boolean;
  profiles: { profile: FwProfile; label: string; state: "on" | "off" | "unknown" }[];
}
export interface FwResult {
  rows: { label: string; ok: boolean; detail: string }[];
  message: string;
}
export const FW_STATE_LABEL: Record<FwPlan["profiles"][number]["state"], string> = { on: "an", off: "aus", unknown: "nicht lesbar" };

/** „Privates Netzwerk und Öffentliches Netzwerk“ */
export function fwEnableText(p: FwPlan): string {
  const labels = p.profiles.filter((x) => p.enable.includes(x.profile)).map((x) => x.label);
  return labels.length <= 1 ? (labels[0] ?? "") : `${labels.slice(0, -1).join(", ")} und ${labels[labels.length - 1]}`;
}

// ---- C) Systemdateien ----------------------------------------------------------------------

export interface ToolResult {
  kind: "ok" | "done" | "failed";
  code: number;
  message: string;
}
export interface SysfilesResult {
  dism: ToolResult | null;
  sfc: ToolResult | null;
  cancelled: boolean;
  message: string;
}
export interface OutputChunk {
  phase: "dism" | "sfc";
  text: string;
}

/** Feste Befehle (nur zur Anzeige – ausgeführt wird, was in repair.rs steht; Test vergleicht). */
export const DISM_CMD = "Dism.exe /Online /Cleanup-Image /RestoreHealth";
export const SFC_CMD = "sfc.exe /scannow";

export const SYSFILES_POINTS = [
  "Dauer: meist 15 bis 45 Minuten, auf langsamen Geräten länger. Der PC bleibt benutzbar, wird aber träger.",
  "Internet: DISM holt fehlende Ersatzdateien in der Regel über Windows Update. Ohne Internet (oder wenn die Firma Windows Update steuert) kann DISM scheitern – SFC läuft trotzdem.",
  "Sys-Conf bricht DISM und SFC nie mittendrin ab. „Abbrechen“ wirkt erst nach DISM, bevor SFC startet.",
  "Sys-Conf bitte offen lassen. Wird es geschlossen, laufen DISM bzw. SFC unsichtbar weiter, das Ergebnis steht dann nur in den Logdateien.",
  "Sys-Conf startet den PC nie neu. Wurden Dateien ersetzt, ist ein Neustart später sinnvoll.",
];

/** Ausgabe-Puffer: `\r` überschreibt die aktuelle Zeile (Fortschrittsbalken von DISM), höchstens `max` Zeilen. */
export function appendOutput(lines: string[], chunk: string, max = 300): string[] {
  const out = lines.length ? [...lines] : [""];
  for (const part of chunk.replace(/\r\n/g, "\n").split(/(\n|\r)/)) {
    if (part === "\n") out.push("");
    else if (part === "\r") out[out.length - 1] = "";
    else if (part) out[out.length - 1] += part;
  }
  return out.length > max ? out.slice(out.length - max) : out;
}

export const CLOSE_WARNING =
  "DISM bzw. SFC läuft noch. Wird Sys-Conf jetzt beendet, laufen sie unsichtbar zu Ende – das Ergebnis steht dann nur in den Logdateien (dism.log, CBS.log). Trotzdem beenden?";
