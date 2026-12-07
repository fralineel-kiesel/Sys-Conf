// Typen des Moduls „Leistung“ (Etappe 4) – wie die Rust-Structs in src-tauri/src/perf/.
// Das Frontend schickt nur IDs und erlaubte Werte; Pfade/Befehle kennt nur das Backend.

export type PerfValue =
  | { k: "bool"; v: boolean }
  | { k: "num"; v: number }
  | { k: "guid"; v: string }
  /** Rohbytes (StartupApproved) – kommt nie vom Frontend */
  | { k: "raw"; v: string }
  /** Registry-Wert fehlt (Windows-Standard) */
  | { k: "unset" };

/** privacy/shell: Einstellungen des Moduls Einrichten (Etappe 5) – dieselbe Whitelist */
export type PerfGroup = "power" | "visual" | "startup" | "extras" | "privacy" | "shell";
/** choice: Auswahl aus festen Zahlenwerten (z. B. Suche in der Taskleiste) */
export type PerfKind = "toggle" | "minutes" | "mode" | "scheme" | "info" | "choice";
export type Avail = "ok" | "admin" | "policy" | "missing" | "unreadable" | "readonly";
export type ModeId = "saver" | "balanced" | "performance";

export interface PerfOpt {
  value: PerfValue;
  label: string;
}

export interface SettingState {
  id: string;
  group: PerfGroup;
  label: string;
  help: string;
  kind: PerfKind;
  /** Rohwert; null = nicht lesbar */
  value: PerfValue | null;
  /** wirksamer Wert (fehlend → Windows-Standard); null = unbekannt */
  effective: PerfValue | null;
  avail: Avail;
  why: string;
  admin: boolean;
  relogin: boolean;
  win11Only: boolean;
  unsettable: boolean;
  options: PerfOpt[];
  uiGroup: string | null;
}

export type StartupSource = "hkcu" | "hklm" | "hklm32" | "userfolder" | "commonfolder";

export interface StartupEntry {
  id: string;
  name: string;
  /** volle Befehlszeile – nur als Tooltip, nie im Bericht */
  command: string;
  /** Programmpfad ohne Argumente */
  path: string;
  publisher: string | null;
  source: StartupSource;
  sourceLabel: string;
  /** null = Zustand unklar */
  enabled: boolean | null;
  fileMissing: boolean | null;
  protected: string | null;
  raw: PerfValue;
}

export interface Caps {
  powerMode: boolean;
  battery: boolean;
  admin: boolean;
  win11: boolean;
  build: number;
  balancedActive: boolean;
  hibernate: boolean | null;
}

export interface ModeInfo {
  id: ModeId;
  label: string;
  summary: string;
  targets: { id: string; value: PerfValue }[];
  notes: string[];
}

export interface SnapInfo {
  id: string;
  at: number;
  label: string;
  items: number;
}

export interface HistoryInfo {
  entries: SnapInfo[];
  hiddenForeign: number;
  notice: string | null;
}

export interface Drift {
  id: string;
  label: string;
  expected: string;
  now: string;
}

export interface PerfState {
  settings: SettingState[];
  startup: StartupEntry[];
  startupNotes: string[];
  caps: Caps;
  modes: ModeInfo[];
  currentMode: ModeId | null;
  history: HistoryInfo;
  drift: Drift[];
}

export interface PlanRequest {
  changes: { id: string; value: PerfValue }[];
  mode: ModeId | null;
  restore: string | null;
}

export type StepAction = "change" | "same" | "skip";

export interface PlanStep {
  id: string;
  label: string;
  group: PerfGroup;
  from: PerfValue | null;
  to: PerfValue;
  fromText: string;
  toText: string;
  action: StepAction;
  reason: string;
  notes: string[];
  admin: boolean;
  uiGroup: string | null;
}

export interface Plan {
  id: number;
  label: string;
  restore: boolean;
  steps: PlanStep[];
  notes: string[];
  changes: number;
}

export type Outcome = "changed" | "same" | "skipped" | "failed";

export interface OutcomeRow {
  id: string;
  label: string;
  group: PerfGroup;
  result: Outcome;
  reason: string;
  fromText: string;
  toText: string;
  needsAdmin: boolean;
  relogin: boolean;
  uiGroup: string | null;
}

export interface ApplyResult {
  /** leer = nichts geändert */
  snapshotId: string;
  label: string;
  rows: OutcomeRow[];
  cancelled: boolean;
  changed: number;
  failed: number;
  needsAdmin: boolean;
  relogin: boolean;
}

export interface PerfProgress {
  done: number;
  total: number;
}
