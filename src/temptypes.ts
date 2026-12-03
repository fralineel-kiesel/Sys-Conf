// Typen des Moduls „Temps“ und der SMART-Details – wie die Rust-Structs
// (src-tauri/src/temps.rs, smart.rs; JSON in camelCase).
import type { Val } from "./infotypes";

/** "ok" = normal, "warm", "hot" = heiss */
export type TempLevel = "ok" | "warm" | "hot";

export interface Limits {
  warm: number;
  hot: number;
  /** "device" = vom Laufwerk gemeldet, "default" = Standardschwellen von Sys-Conf */
  source: "device" | "default";
}

export interface TempReading {
  /** °C, eine Nachkommastelle (angezeigt wird gerundet) */
  value: number;
  limits: Limits;
  level: TempLevel;
}

export interface CpuBlock {
  name: Val<string>;
  vendor: "intel" | "amd" | "other";
  load: Val<number>;
  clockMhz: Val<number>;
  temp: Val<TempReading>;
  /** z. B. „CPU-Paket“ oder „Tctl/Tdie“ */
  tempLabel: string | null;
  /** Hinweis zur Quelle (z. B. TjMax geschätzt) */
  tempNote: string | null;
  /** CPU-Temperatur braucht PawnIO (nicht installiert/nicht bereit) */
  needsDriver: boolean;
}

export interface GpuBlock {
  name: string;
  vendor: "nvidia" | "amd" | "intel" | "microsoft" | "other";
  /** "nvml" | "windows" | "none" */
  source: string;
  integrated: boolean;
  basicDriver: boolean;
  temp: Val<TempReading>;
  fanPercent: Val<number>;
  fanRpm: Val<number>;
  clockMhz: Val<number>;
  load: Val<number>;
  powerW: Val<number>;
}

export interface DriveTemp {
  index: number;
  model: Val<string>;
  kind: string;
  temp: Val<TempReading>;
}

export interface ZoneTemp {
  /** z. B. "_TZ.TZ00" */
  name: string;
  value: number;
}

export interface TempsSnapshot {
  cpu: CpuBlock | null;
  gpus: Val<GpuBlock[]> | null;
  drives: Val<DriveTemp[]> | null;
  zones: Val<ZoneTemp[]> | null;
}

export interface TempsRequest {
  cpu?: boolean;
  gpu?: boolean;
  drives?: boolean;
  zones?: boolean;
  /** Sitzung offen halten (Temps-Seite); false = Einmal-Messung (Übersicht, Bericht) */
  keep?: boolean;
}

// ---- SMART -----------------------------------------------------------------------

export interface NvmeHealth {
  criticalWarning: number;
  criticalWarnings: string[];
  temperatureC: number | null;
  availableSpare: number | null;
  spareThreshold: number | null;
  percentageUsed: number;
  dataReadBytes: number | null;
  dataWrittenBytes: number | null;
  powerCycles: number | null;
  powerOnHours: number | null;
  unsafeShutdowns: number | null;
  mediaErrors: number | null;
}

export interface AtaAttr {
  id: number;
  name: string;
  current: number;
  worst: number;
  raw: number;
  value: number | null;
  unit: string;
  mark: "warn" | "err" | null;
}

export interface SmartMark {
  level: "warn" | "err";
  text: string;
}

export interface SmartDetails {
  protocol: "nvme" | "ata";
  nvme: NvmeHealth | null;
  ata: AtaAttr[] | null;
  marks: SmartMark[];
}

// ---- PawnIO (optionale Komponente für die CPU-Temperatur) ---------------------------

/** Zustand wie `pawnio::PawnioStatus` (Rust). */
export type PawnioState = "missing" | "ready" | "admin" | "reboot" | "error" | "busy";

export interface PawnioStatus {
  state: PawnioState;
  /** installierte Version laut Windows (Registry) */
  version: string | null;
  installedBySysconf: boolean;
  /** konkrete Meldung (Fehler, Hinweis) */
  message: string | null;
  /** PawnIO_setup.exe liegt neben sys-conf.exe (Offline-Installation) */
  localInstaller: boolean;
  /** Version, die Sys-Conf installieren würde */
  pinnedVersion: string;
  uninstallAvailable: boolean;
}

export interface PawnioProgress {
  phase: "download" | "verify" | "install" | "uninstall";
  done: number;
  total: number | null;
}

export interface PawnioResult {
  outcome: "done" | "rebootRequired" | "cancelled" | "failed";
  message: string;
}
