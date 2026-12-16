// Typen des Moduls „Einrichten“ (Etappe 5) – wie die Rust-Structs in src-tauri/src/setup/.
// Das Frontend schickt nur IDs und erlaubte Werte; Paketnamen, Pfade und Befehle kennt nur das Backend.
import type { PerfValue, StepAction } from "./perftypes";

export type AppWin = "both" | "w10" | "w11";
export type AppCategory = "games" | "services" | "office" | "other";

export interface AppRow {
  id: string;
  label: string;
  publisher: string;
  summary: string;
  win: AppWin;
  category: AppCategory;
  recommended: boolean;
  note: string | null;
  version: string;
  /** Grund, warum die Zeile gesperrt ist – null = wählbar */
  locked: string | null;
}

export interface AppsState {
  available: boolean;
  reason: string;
  rows: AppRow[];
}

export interface WingetInfo {
  available: boolean;
  /** Version des App Installers (enthält winget) */
  version: string | null;
  reason: string;
}

export interface ProgramInfo {
  id: string;
  name: string;
  publisher: string;
  summary: string;
  /** Hinweis in der Zeile und im Anwenden-Sheet (z. B. Lizenz im Firmeneinsatz) */
  note?: string | null;
  /** Gruppe in der Oberfläche (Etappe 7: Browser oben, zuklappbar) */
  group?: "browser" | "other";
  /** Link-ID der Herstellerseite (links.rs) – nur Browser */
  link?: string | null;
  /** „machine“ = für alle Konten, „user“ = nur das Konto, unter dem winget läuft (laut Manifest) */
  scope?: "machine" | "user";
}

/** Prozess- und Sitzungskonto (system::Accounts) */
export interface Accounts {
  user: string;
  sessionUser: string | null;
}

export interface KeyboardInfo {
  language: string;
  layout: string;
  id: string;
}

export type StepKind = "einstellung" | "appEntfernen" | "programmInstallieren";
/** Etappe 7: Schrittart im Protokoll – zusätzlich die Reparaturen aus Checks */
export type LogKind = StepKind | "reparatur";
export type RowResult = "done" | "alreadyDone" | "skipped" | "failed" | "rebootNeeded";

export interface LogView {
  at: number;
  kind: LogKind;
  label: string;
  id: string;
  result: RowResult;
  reason: string;
}

export interface LogInfo {
  entries: LogView[];
  hiddenForeign: number;
  notice: string | null;
}

export interface PresetInfo {
  /** Dateiname bzw. „builtin:fresh“ */
  file: string;
  name: string;
  description: string;
  builtin: boolean;
  settings: number;
  apps: number;
  programs: number;
  error: string | null;
}

export interface SetupState {
  apps: AppsState;
  winget: WingetInfo;
  programs: ProgramInfo[];
  admin: boolean;
  /** Sys-Conf läuft unter einem anderen Konto als dem angemeldeten (null = unbekannt) */
  otherAccount: boolean | null;
  accounts: Accounts;
  win11: boolean;
  build: number;
  keyboard: KeyboardInfo;
  log: LogInfo;
  presets: PresetInfo[];
  rebootPending: boolean;
}

export interface ProgramWish {
  id: string;
  fromPreset: boolean;
}

export interface SetupRequest {
  settings: { id: string; value: PerfValue }[];
  apps: string[];
  programs: ProgramWish[];
  allUsers: boolean;
}

export interface SetupStep {
  kind: StepKind;
  id: string;
  label: string;
  publisher: string;
  fromText: string;
  toText: string;
  action: StepAction;
  reason: string;
  notes: string[];
  custom: boolean;
  uiGroup: string | null;
}

export interface SetupPlan {
  id: number;
  steps: SetupStep[];
  notes: string[];
  allUsers: boolean;
  admin: boolean;
  settingsCount: number;
  appsCount: number;
  programsCount: number;
}

export interface Ack {
  apps: boolean;
  programs: boolean;
  licenses: boolean;
}

export interface SetupRow {
  kind: StepKind;
  id: string;
  label: string;
  result: RowResult;
  reason: string;
  fromText: string;
  toText: string;
  /** bereinigte letzte Zeilen von winget – nur als Text anzeigen */
  output: string;
  needsAdmin: boolean;
  uiGroup: string | null;
}

export interface SetupResult {
  snapshotId: string;
  snapshotError: string | null;
  rows: SetupRow[];
  cancelled: boolean;
  done: number;
  failed: number;
  reboot: boolean;
  logError: string | null;
}

export interface SetupProgress {
  group: 1 | 2 | 3;
  done: number;
  total: number;
  label: string;
}

export type UpdateCategory = "security" | "driver" | "quality" | "other";

export interface UpdateItem {
  title: string;
  kb: string | null;
  category: UpdateCategory;
  size: number | null;
  reboot: boolean;
}

export interface UpdateResult {
  updates: UpdateItem[];
  cancelled: boolean;
  rebootPending: boolean;
}

export interface PresetSetting {
  id: string;
  value: PerfValue;
}

export interface PresetProgram {
  id: string;
  curated: boolean;
}

export interface Skipped {
  what: string;
  value: string;
  reason: string;
}

export interface Preset {
  name: string;
  description: string;
  settings: PresetSetting[];
  apps: string[];
  programs: PresetProgram[];
  skipped: Skipped[];
}

export interface ImportResult {
  preset: PresetInfo;
  skipped: number;
}

export interface PresetSelection {
  settings: { id: string; value: PerfValue }[];
  apps: string[];
  programs: string[];
}

/** Ziel aus der festen Link-Liste (links.rs) */
export interface LinkInfo {
  id: string;
  url: string;
}
export interface LinkOpened {
  opened: boolean;
  elevated: boolean;
  url: string;
  message: string;
}
