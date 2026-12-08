// Daten des Moduls „Infos“ im Speicher – EIN Zwischenspeicher für Reiter, Übersicht
// und Bericht-Export:
// * geladen wird erst, wenn jemand die Daten braucht (Reiter öffnen, Übersicht, Bericht)
// * bleibt im Speicher bis „Aktualisieren“ (F5) – im Hintergrund wird nie neu gelesen
// * gleichzeitige Anfragen teilen sich einen Aufruf
import { backend, errorText } from "./api";
import { HEALTH_TIMEOUT_MS, withTimeout } from "./infoutil";
import type { BatteryInfo, DiskHealth, HardwareInfo, Program, StorageInfo, SystemInfo } from "./infotypes";

export interface InfoData {
  system: SystemInfo;
  hardware: HardwareInfo;
  storage: StorageInfo;
  health: DiskHealth[];
  battery: BatteryInfo;
  batteryPresent: boolean;
  software: Program[];
}
export type InfoKind = keyof InfoData;

const loaders: { [K in InfoKind]: () => Promise<InfoData[K]> } = {
  system: backend.infoSystem,
  hardware: backend.infoHardware,
  storage: backend.infoStorage,
  // Langsam (PowerShell): mit Zeitlimit, damit „wird geprüft …“ immer endet
  health: () => withTimeout(backend.infoDiskHealth(), HEALTH_TIMEOUT_MS),
  battery: backend.infoBattery,
  batteryPresent: backend.infoBatteryPresent,
  software: backend.infoSoftware,
};

interface Entry {
  data?: unknown;
  error?: string;
  pending?: Promise<unknown>;
  /** zählt hoch bei jedem Neuladen – alte Antworten werden verworfen */
  gen: number;
}

const entries = new Map<InfoKind, Entry>();
const listeners = new Set<(kind: InfoKind) => void>();

const entry = (k: InfoKind): Entry => {
  let e = entries.get(k);
  if (!e) entries.set(k, (e = { gen: 0 }));
  return e;
};

export const info = {
  /** Daten, falls schon geladen. */
  get<K extends InfoKind>(k: K): InfoData[K] | undefined {
    return entry(k).data as InfoData[K] | undefined;
  },
  /** Fehlermeldung des letzten Ladens (ganzer Befehl gescheitert). */
  error(k: InfoKind): string | undefined {
    return entry(k).error;
  },
  loading(k: InfoKind): boolean {
    return entry(k).pending !== undefined;
  },
  /** Laden (oder vorhandene Daten liefern). `force` = neu lesen (F5). */
  load<K extends InfoKind>(k: K, force = false): Promise<InfoData[K]> {
    const e = entry(k);
    if (!force && e.data !== undefined) return Promise.resolve(e.data as InfoData[K]);
    if (!force && e.pending) return e.pending as Promise<InfoData[K]>;
    const gen = ++e.gen;
    const p = loaders[k]()
      .then((d) => {
        if (gen === e.gen) {
          e.data = d;
          e.error = undefined;
        }
        return d;
      })
      .catch((err) => {
        if (gen === e.gen) e.error = errorText(err);
        throw err;
      })
      .finally(() => {
        if (gen === e.gen) {
          e.pending = undefined;
          for (const fn of listeners) fn(k);
        }
      });
    e.pending = p;
    for (const fn of listeners) fn(k);
    return p as Promise<InfoData[K]>;
  },
  /** Wird aufgerufen, wenn Daten ankommen oder ein Laden beginnt. */
  onChange(fn: (kind: InfoKind) => void): void {
    listeners.add(fn);
  },
};
