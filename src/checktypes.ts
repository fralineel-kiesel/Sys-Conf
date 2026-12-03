// Typen des Moduls „Checks“ (Etappe 3) – wie die Rust-Structs in src-tauri/src/checks/.

/** good = in Ordnung (grün), hint = Hinweis (gelb), problem = Problem (rot), unknown = nicht prüfbar (grau) */
export type CheckStatus = "good" | "hint" | "problem" | "unknown";

export type CheckGroup = "hardware" | "windows" | "security" | "win11";

export interface Finding {
  id: string;
  group: CheckGroup;
  title: string;
  status: CheckStatus;
  value: string;
  /** ein Satz Erklärung (bei „nicht prüfbar“ der Grund) */
  explain: string;
  /** „Was tun“ in kurzen Schritten */
  steps: string[];
  /** Öffnen-Ziel aus der festen Liste im Backend (checks/open.rs) */
  open: string | null;
  /** nicht prüfbar, weil Adminrechte fehlen */
  admin: boolean;
  /** Zusatzzeilen (z. B. Geräteliste) */
  details: string[];
}

export interface JobInfo {
  id: string;
  group: CheckGroup;
  title: string;
}

export interface CheckRun {
  /** Unix-Sekunden */
  at: number;
  durationSec: number;
  admin: boolean;
  findings: Finding[];
}

export type CoolingPhase = "baseline" | "load" | "cooldown";
export type CoolingEnd = "done" | "limit" | "user" | "hidden" | "closing" | "watchdog" | "readFailed" | "sleep";

export interface CoolingResult {
  at: number;
  minutes: number;
  vendor: string;
  status: CheckStatus;
  verdict: string;
  explain: string;
  steps: string[];
  end: CoolingEnd;
  baseline: number | null;
  max: number | null;
  meanLoad: number | null;
  clockStart: number | null;
  clockEnd: number | null;
  afterCooldown: number | null;
  throttleShare: number | null;
  limit: number;
  onBattery: boolean;
}

export interface LastResult {
  checks: CheckRun | null;
  cooling: CoolingResult | null;
}

export interface CoolingSample {
  /** ms seit Start */
  t: number;
  phase: CoolingPhase;
  temp: number | null;
  clock: number | null;
  throttling: boolean | null;
}

export interface CoolingState {
  running: boolean;
  phase: CoolingPhase | null;
  minutes: number;
  elapsed: number;
  total: number;
  limit: number;
  vendor: string;
  onBattery: boolean;
  /** nur die neuen Messungen ab `since` */
  samples: CoolingSample[];
  result: CoolingResult | null;
}

export interface CoolingAvailability {
  available: boolean;
  /** "ok" | "admin" | "pawnio" | "unsupported" */
  reason: string;
  text: string;
  onBattery: boolean;
  running: boolean;
}
