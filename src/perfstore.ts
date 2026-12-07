// Modul Leistung: EIN Zustand für Seite, Übersicht und Bericht.
//
// * `perf_state` liest nur (Einstellungen, Autostart, Verlauf, Abweichungen) – beim Öffnen der
//   Seite, mit F5, für die Übersicht und den Bericht. Kein Timer, kein Hintergrund.
// * Vormerken passiert NUR hier im Frontend (Map id → Wert). Geschrieben wird ausschliesslich
//   über Plan → Sheet → Anwenden (views/power/sheet.ts).
import { backend, errorText } from "./api";
import { applyMode, modeStillPending, planRequest, prunePending, setPending, type Pending } from "./perfutil";
import type { ModeId, PerfState, PerfValue, PlanRequest } from "./perftypes";

type Listener = () => void;

let current: PerfState | null = null;
let error: string | null = null;
let loading: Promise<PerfState | null> | null = null;
let pending: Pending = new Map();
let pendingMode: ModeId | null = null;
const listeners = new Set<Listener>();

function emit(): void {
  for (const fn of listeners) fn();
}

export const perf = {
  onChange(fn: Listener): () => void {
    listeners.add(fn);
    return () => listeners.delete(fn);
  },
  state: (): PerfState | null => current,
  error: (): string | null => error,
  loading: (): boolean => loading !== null,
  pending: (): Pending => pending,
  pendingMode: (): ModeId | null => pendingMode,

  /** Zustand lesen (einmal; force = neu lesen). Ändert nichts am System. */
  load(force = false): Promise<PerfState | null> {
    if (loading) return loading;
    if (current && !force) return Promise.resolve(current);
    loading = backend
      .perfState()
      .then((s) => {
        current = s;
        error = null;
        // Vorgemerktes, das inzwischen schon so ist (oder verschwunden), fällt weg
        pending = prunePending(pending, s.settings);
        if (pendingMode) {
          const m = s.modes.find((x) => x.id === pendingMode);
          if (!m || !modeStillPending(pending, s.settings, m) || pending.size === 0) pendingMode = null;
        }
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

  /** Einzelschalter vormerken (mehrere IDs = eine Zeile). Ändert noch nichts. */
  set(ids: string[], value: PerfValue): void {
    if (!current) return;
    pending = setPending(pending, current.settings, ids, value);
    if (pendingMode) {
      const m = current.modes.find((x) => x.id === pendingMode);
      if (!m || !modeStillPending(pending, current.settings, m)) pendingMode = null;
    }
    emit();
  },

  /** Modus vormerken (seine Zielwerte). Ändert noch nichts. */
  pickMode(id: ModeId): void {
    if (!current) return;
    const m = current.modes.find((x) => x.id === id);
    if (!m) return;
    pending = applyMode(pending, current.settings, m);
    pendingMode = id;
    emit();
  },

  discard(): void {
    pending = new Map();
    pendingMode = null;
    emit();
  },

  request(): PlanRequest {
    return planRequest(pending, pendingMode);
  },
};
