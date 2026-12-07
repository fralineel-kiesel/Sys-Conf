// Modul Einrichten: EIN Zustand für Seite und Bericht.
//
// * `setup_state` liest nur (Apps der Liste, winget, Programme, Protokoll, Presets) – beim Öffnen der
//   Seite und mit F5. Die Einstellungen kommen aus dem Zustand von Leistung (`perf_state`),
//   weil sie in derselben Whitelist stehen.
// * Vormerken passiert NUR hier im Frontend. Ausgeführt wird ausschliesslich über
//   Plan → Sheet → Anwenden (views/setup/sheet.ts). Ein Preset merkt nur vor.
import { backend, errorText } from "./api";
import type { PerfValue } from "./perftypes";
import { perf } from "./perfstore";
import { setPending } from "./perfutil";
import { emptyPending, mergePreset, prune, recommendApps, toggleApp, toggleProgram, type MergeResult, type SetupPending } from "./setuputil";
import type { Preset, SetupState } from "./setuptypes";

type Listener = () => void;

let current: SetupState | null = null;
let error: string | null = null;
let loading: Promise<SetupState | null> | null = null;
let pending: SetupPending = emptyPending();
/** Läuft gerade ein Anwenden? (Seite gesperrt, Modulwechsel erlaubt) */
let applying = false;
const listeners = new Set<Listener>();

function emit(): void {
  for (const fn of listeners) fn();
}

export const setup = {
  onChange(fn: Listener): () => void {
    listeners.add(fn);
    return () => listeners.delete(fn);
  },
  state: (): SetupState | null => current,
  error: (): string | null => error,
  loading: (): boolean => loading !== null,
  pending: (): SetupPending => pending,
  applying: (): boolean => applying,
  setApplying(on: boolean): void {
    applying = on;
    emit();
  },

  /** Zustand lesen (Einstellungen über perf). Ändert nichts am System. */
  load(force = false): Promise<SetupState | null> {
    if (loading) return loading;
    if (current && !force) return Promise.resolve(current);
    loading = Promise.all([backend.setupState(), perf.load(force)])
      .then(([s, p]) => {
        current = s;
        error = null;
        pending = prune(pending, p?.settings ?? [], s.apps.available ? s.apps.rows : null);
        return s;
      })
      .catch((e) => {
        error = errorText(e);
        return null;
      })
      .finally(() => {
        loading = null;
        emit();
      });
    emit();
    return loading;
  },

  setSetting(ids: string[], value: PerfValue): void {
    const st = perf.state();
    if (!st) return;
    pending = { ...pending, settings: setPending(pending.settings, st.settings, ids, value) };
    emit();
  },
  setApp(id: string, on: boolean): void {
    pending = toggleApp(pending, id, on);
    emit();
  },
  recommend(): void {
    if (current?.apps.available) pending = recommendApps(pending, current.apps.rows);
    emit();
  },
  setProgram(id: string, on: boolean, fromPreset = false): void {
    pending = toggleProgram(pending, id, on, fromPreset);
    emit();
  },
  /** Preset vormerken – führt nie etwas aus. */
  mergePreset(p: Preset): MergeResult {
    const r = mergePreset(pending, p, perf.state()?.settings ?? [], current?.apps.available ? current.apps.rows : null);
    pending = r.pending;
    emit();
    return r;
  },
  discard(): void {
    pending = emptyPending();
    emit();
  },
};
