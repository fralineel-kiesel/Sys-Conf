// Datentypen des Moduls „Infos“ – gleiche Form wie die Rust-Structs
// (sysinfo.rs, hwinfo.rs, storage.rs, battery.rs, software.rs, Felder in camelCase).

/**
 * Ein ausgelesener Wert mit Zustand (val.rs):
 * ok = vorhanden · na = nicht verfügbar (Grund) · empty = nicht hinterlegt (Platzhalter
 * des Herstellers, Rohtext) · admin = nur mit Adminrechten
 */
export type Val<T> = { s: "ok"; v: T } | { s: "na"; why: string } | { s: "empty"; raw: string } | { s: "admin" };

export interface Tpm {
  present: boolean;
  version: string;
  ready: boolean;
}

export interface Device {
  manufacturer: Val<string>;
  model: Val<string>;
  modelCode: string | null;
  serial: Val<string>;
  chassis: Val<string>;
  portable: boolean;
  boardManufacturer: Val<string>;
  boardModel: Val<string>;
  biosVendor: Val<string>;
  biosVersion: Val<string>;
  /** "YYYY-MM-DD" */
  biosDate: Val<string>;
  bootMode: Val<string>;
  /** "on" | "off" | "unsupported" */
  secureBoot: Val<string>;
  tpm: Val<Tpm>;
}

export interface WindowsInfo {
  installDate: Val<number>;
  bootTime: Val<number>;
  uptimeSec: Val<number>;
  fastStartup: boolean | null;
  /** "activated" | "notification" | "grace" | "notActivated" */
  activation: Val<string>;
  license: Val<string>;
  partialKey: Val<string>;
}

export interface UserInfo {
  computerName: string;
  userName: Val<string>;
  adminMember: Val<boolean>;
  elevated: boolean;
  /** "domain" | "workgroup" | "none" | "entra" (nur Entra ID) | "hybrid" (Domäne + Entra ID) */
  joinType: Val<string>;
  joinName: Val<string>;
}

export interface RegionInfo {
  uiLanguage: Val<string>;
  format: Val<string>;
  timeZone: Val<string>;
  /** installierte Layouts, erstes = Standard */
  keyboards: Val<string[]>;
  /** gerade aktives Layout (Vordergrund-Fenster) */
  keyboardActive: Val<string>;
}

export interface SystemInfo {
  device: Device;
  windows: WindowsInfo;
  user: UserInfo;
  region: RegionInfo;
}

export interface Cpu {
  name: Val<string>;
  shortName: string | null;
  vendor: Val<string>;
  cores: Val<number>;
  threads: Val<number>;
  pCores: number | null;
  eCores: number | null;
  baseMhz: Val<number>;
  l2Kb: Val<number>;
  l3Kb: Val<number>;
  /** "on" | "off" | "hypervisor" */
  virtualization: Val<string>;
}

export interface MemModule {
  slot: string;
  /** 0 = leer */
  sizeMb: number;
  kind: string | null;
  form: string | null;
  speed: number | null;
  configuredSpeed: number | null;
  manufacturer: Val<string>;
  partNumber: Val<string>;
  soldered: boolean;
}

export interface Memory {
  installed: Val<number>;
  usable: Val<number>;
  used: Val<number>;
  available: Val<number>;
  modules: Val<MemModule[]>;
}

export interface Gpu {
  name: string;
  driverVersion: Val<string>;
  driverDate: Val<string>;
  provider: Val<string>;
  memory: Val<number>;
  shared: boolean;
  basicDriver: boolean;
}

export interface Display {
  name: string;
  internal: boolean;
  width: number;
  height: number;
  hz: number | null;
  scale: number | null;
  primary: boolean;
}

export interface HardwareInfo {
  cpu: Cpu;
  memory: Memory;
  gpus: Val<Gpu[]>;
  displays: Val<Display[]>;
}

export type DiskKind = "nvme-ssd" | "sata-ssd" | "ssd" | "hdd" | "usb" | "sd" | "virtual" | "unknown";

export interface PhysicalDisk {
  index: number;
  model: Val<string>;
  serial: Val<string>;
  size: Val<number>;
  kind: DiskKind;
}

export interface Volume {
  letter: string;
  label: Val<string>;
  fs: Val<string>;
  size: Val<number>;
  free: Val<number>;
  system: boolean;
  kind: "fixed" | "removable" | "network" | "cdrom" | "ram";
  remotePath: string | null;
  /** physisches Laufwerk (für die Gesundheit des Systemlaufwerks) */
  diskIndex: number | null;
}

export interface StorageInfo {
  disks: Val<PhysicalDisk[]>;
  volumes: Val<Volume[]>;
}

export interface DiskHealth {
  index: number;
  health: "healthy" | "warning" | "unhealthy" | "unknown";
}

export interface BatteryHealth {
  percent: number;
  capped: boolean;
}

export interface Battery {
  name: Val<string>;
  manufacturer: Val<string>;
  chemistry: Val<string>;
  designMwh: Val<number>;
  fullMwh: Val<number>;
  cycles: Val<number>;
  health: Val<BatteryHealth>;
  chargePct: Val<number>;
}

export interface BatteryInfo {
  batteries: Val<Battery[]>;
  acOnline: boolean | null;
  charging: boolean | null;
  chargePct: number | null;
  remainingSec: number | null;
}

export interface Program {
  name: string;
  version: string | null;
  publisher: string | null;
  /** "YYYY-MM-DD" */
  installDate: string | null;
  source: "machine" | "user";
  hidden: boolean;
}
