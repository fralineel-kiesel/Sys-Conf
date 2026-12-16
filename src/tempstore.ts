// Gemeinsamer Stand des Moduls „Temps“ für Seite, Übersicht und Bericht.
// * Die Seite Temps schreibt hier ihren Verlauf (Min/Max seit dem Öffnen) und den letzten Messwert.
// * Übersicht und Bericht machen höchstens EINE Einzelmessung (`measureOnce`) – nie Polling.
// Gemessen wird nie im Hintergrund: Ohne offene Seite gibt es nur diese Einzelmessungen.
import { backend } from "./api";
import { createHistory, type History } from "./tempsutil";
import type { TempsSnapshot } from "./temptypes";

export interface TempSession {
  /** ms: Seite geöffnet */
  since: number;
  /** ms: Seite verlassen (null = noch offen) */
  until: number | null;
}

let session: TempSession | null = null;
/** Übergabe Seite ↔ Kompaktansicht: der nächste begin() setzt den Verlauf nicht zurück. */
let carry = false;
const histories = new Map<string, History>();
let lastSnapshot: TempsSnapshot | null = null;

export const temps = {
  /**
   * Seite Temps (oder Kompaktansicht „Temps“) wird geöffnet: Verlauf und Min/Max beginnen neu –
   * ausser direkt nach `handover()`: dann läuft derselbe Verlauf weiter (gross ↔ klein, Etappe 7).
   */
  begin(now = Date.now()): void {
    if (carry && session) {
      carry = false;
      session.until = null;
      return;
    }
    carry = false;
    histories.clear();
    session = { since: now, until: null };
  },
  /** Seite Temps verlassen: Min/Max bleiben für den Bericht stehen. */
  end(now = Date.now()): void {
    if (session && session.until === null) session.until = now;
  },
  /** Gleich wechselt die Anzeige zwischen Seite und Kompaktansicht: Verlauf behalten. */
  handover(): void {
    carry = true;
  },
  session: (): TempSession | null => session,
  history(key: string): History {
    let h = histories.get(key);
    if (!h) histories.set(key, (h = createHistory()));
    return h;
  },
  /** Min/Max aller Sensoren (nur, wenn die Seite geöffnet war). */
  stats(): Record<string, { min: number | null; max: number | null }> {
    const out: Record<string, { min: number | null; max: number | null }> = {};
    for (const [k, h] of histories) out[k] = { min: h.min, max: h.max };
    return out;
  },
  /** Letzte Messung zusammenführen (Gruppen, die diese Runde fehlen, bleiben). */
  note(s: TempsSnapshot): void {
    lastSnapshot = {
      cpu: s.cpu ?? lastSnapshot?.cpu ?? null,
      gpus: s.gpus ?? lastSnapshot?.gpus ?? null,
      drives: s.drives ?? lastSnapshot?.drives ?? null,
      zones: s.zones ?? lastSnapshot?.zones ?? null,
    };
  },
  last: (): TempsSnapshot | null => lastSnapshot,
  /** Einzelmessung aller Sensoren (Übersicht, Bericht). Öffnet keine dauerhafte Sitzung. */
  async measureOnce(): Promise<TempsSnapshot> {
    const s = await backend.tempsRead({ cpu: true, gpu: true, drives: true, zones: true, keep: false });
    temps.note(s);
    return s;
  },
};
