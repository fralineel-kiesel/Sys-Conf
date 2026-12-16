// Modul Checks: EIN Zustand für Seite, Übersicht und Bericht.
//
// * Das letzte Ergebnis DIESES Geräts kommt aus config.json (Backend, gebunden an die
//   MachineGuid) – einmal geladen, bis zum nächsten Lauf.
// * „Prüfung starten“ führt die Prüfungen aus der festen Liste des Backends aus, höchstens
//   PARALLEL_JOBS gleichzeitig. Jede Prüfung hat im Backend ihr eigenes Zeitlimit; scheitert
//   oder hängt eine, wird nur ihre Zeile „nicht prüfbar“.
// * Nur auf Klick – nie automatisch, nie im Hintergrund. Ein gestarteter Lauf läuft zu Ende
//   (höchstens ~30 s), auch wenn man kurz das Modul wechselt; „Abbrechen“ stoppt ihn.
import { backend, errorText } from "./api";
import { PARALLEL_JOBS } from "./checksutil";
import type { CheckRun, CoolingResult, Finding, JobInfo, LastResult } from "./checktypes";
import { state } from "./state";

export interface RunProgress {
  running: boolean;
  done: number;
  total: number;
  /** Befunde dieses Laufs (in der Reihenfolge der Prüfungen) */
  findings: Finding[];
  /** Laufende Prüfungen (Titel) */
  current: string[];
  cancelled: boolean;
}

type Listener = () => void;

let last: LastResult | null = null;
let loading: Promise<LastResult> | null = null;
let progress: RunProgress | null = null;
let gen = 0;
const listeners = new Set<Listener>();

function emit(): void {
  for (const fn of listeners) fn();
}

/** Ein Job, der scheitert, wird zur grauen Zeile – nie zur Fehlerseite. */
function failed(job: JobInfo, e: unknown): Finding {
  return { id: job.id, group: job.group, title: job.title, status: "unknown", value: "nicht prüfbar", explain: errorText(e), steps: [], open: null, admin: false, details: [] };
}

export const checks = {
  onChange(fn: Listener): () => void {
    listeners.add(fn);
    return () => listeners.delete(fn);
  },

  /** Letztes gespeichertes Ergebnis (lädt beim ersten Aufruf). */
  load(force = false): Promise<LastResult> {
    if (last && !force) return Promise.resolve(last);
    if (!loading || force) {
      loading = backend
        .checksLoadLast()
        .catch(() => ({ checks: null, cooling: null }) as LastResult)
        .then((r) => {
          last = r;
          loading = null;
          emit();
          return r;
        });
    }
    return loading;
  },

  last(): LastResult | null {
    return last;
  },

  progress(): RunProgress | null {
    return progress;
  },

  running(): boolean {
    return !!progress?.running;
  },

  /** Kühlungs-Ergebnis übernehmen (das Backend hat es schon gespeichert). */
  setCooling(c: CoolingResult | null): void {
    last = { checks: last?.checks ?? null, cooling: c };
    emit();
  },

  /** „Prüfung starten“. Gibt den Lauf zurück (null = abgebrochen). */
  async start(): Promise<CheckRun | null> {
    if (progress?.running) return null;
    const my = ++gen;
    const startedAt = Date.now();
    progress = { running: true, done: 0, total: 0, findings: [], current: [], cancelled: false };
    emit();

    let jobs: JobInfo[];
    try {
      jobs = await backend.checksJobs();
    } catch (e) {
      progress = { ...progress, running: false };
      emit();
      throw e;
    }
    if (my !== gen) return null;
    progress.total = jobs.length;
    emit();

    const results = new Map<string, Finding[]>();
    let next = 0;
    const worker = async () => {
      while (my === gen && next < jobs.length) {
        const job = jobs[next++];
        progress!.current = [...progress!.current, job.title];
        emit();
        let out: Finding[];
        try {
          out = await backend.checksRun(job.id);
        } catch (e) {
          out = [failed(job, e)];
        }
        if (my !== gen) return; // abgebrochen: Ergebnis verwerfen
        results.set(job.id, out);
        progress!.done++;
        progress!.current = progress!.current.filter((t) => t !== job.title);
        progress!.findings = jobs.flatMap((j) => results.get(j.id) ?? []);
        emit();
      }
    };
    await Promise.all(Array.from({ length: Math.min(PARALLEL_JOBS, jobs.length) }, worker));
    if (my !== gen) return null;

    const run: CheckRun = {
      at: Math.floor(Date.now() / 1000),
      durationSec: Math.round((Date.now() - startedAt) / 1000),
      admin: state.isAdmin,
      findings: progress.findings,
    };
    progress = { ...progress, running: false, current: [] };
    last = { checks: run, cooling: last?.cooling ?? null };
    emit();
    // Speichern (gebunden an dieses Gerät); scheitert das, bleibt das Ergebnis trotzdem sichtbar
    try {
      await backend.checksSaveLast(run);
    } catch (e) {
      throw new Error(`Ergebnis nicht gespeichert: ${errorText(e)}`);
    }
    return run;
  },

  /**
   * Etappe 7: Nach einer Reparatur EINE Prüfung neu ausführen und ihre Zeilen im gespeicherten
   * Ergebnis ersetzen (nur wenn es ein Ergebnis gibt und gerade kein Lauf läuft).
   * Gibt die neuen Befunde zurück.
   */
  async recheck(jobId: string): Promise<Finding[]> {
    const out = await backend.checksRun(jobId);
    const run = last?.checks;
    if (!run || progress?.running) return out;
    const mine = (f: Finding) => f.id === jobId || f.id.startsWith(`${jobId}-`);
    const at = run.findings.findIndex(mine);
    const rest = run.findings.filter((f) => !mine(f));
    const findings = at < 0 ? [...rest, ...out] : [...rest.slice(0, at), ...out, ...rest.slice(at)];
    const next: CheckRun = { ...run, findings };
    last = { checks: next, cooling: last?.cooling ?? null };
    if (progress && !progress.running) progress = null; // ein abgebrochener Lauf zeigt sonst die alten Zeilen
    emit();
    try {
      await backend.checksSaveLast(next);
    } catch {
      // Ergebnis bleibt sichtbar; Speichern ist nicht kritisch
    }
    return out;
  },

  /** Abbrechen: keine weiteren Prüfungen; laufende enden im Backend von selbst (Zeitlimit). */
  cancel(): void {
    if (!progress?.running) return;
    gen++;
    progress = { ...progress, running: false, current: [], cancelled: true };
    emit();
  },
};
