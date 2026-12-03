// Mock für PawnIO (nur im Browser, `npm run dev`). Startzustand über ?pawnio=:
//   missing  (Standard) nicht installiert → [PawnIO installieren …]
//   ready    installiert und nutzbar (über Sys-Conf installiert, deinstallierbar)
//   reboot   installiert, Windows braucht einen Neustart
//   error    installiert, Treiber läuft nicht (z. B. Speicher-Integrität)
//   busy     Installation läuft gerade (Fortschritt + Abbrechen)
//   foreign  von einem anderen Programm installiert (Deinstallieren gesperrt)
//   admin    installiert, Sys-Conf läuft ohne Adminrechte
// Zusätzlich: ?pawnio-local=1 → PawnIO_setup.exe liegt neben sys-conf.exe;
// ?pawnio-fail=hash|uac|code → die Installation scheitert an der Prüfung / UAC / Fehlercode.
import { events } from "./events";
import type { PawnioResult, PawnioState, PawnioStatus } from "./temptypes";

const params = new URLSearchParams(location.search);
const start = params.get("pawnio") ?? (params.get("temps") === "hot" ? "ready" : "missing");
const fail = params.get("pawnio-fail");
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

const STATES: PawnioState[] = ["missing", "ready", "admin", "reboot", "error", "busy"];
let state: PawnioState = start === "foreign" ? "ready" : (STATES as string[]).includes(start) ? (start as PawnioState) : "missing";
let bySysconf = start === "ready" || start === "reboot";
let cancelled = false;
/** In dieser Mock-Sitzung installiert (dann gilt die Admin-Regel wie im echten Backend) */
let installedHere = false;

const MESSAGES: Partial<Record<PawnioState, string>> = {
  admin: "PawnIO ist installiert. Zum Auslesen braucht Sys-Conf Administratorrechte.",
  reboot: "Windows braucht einen Neustart, bevor PawnIO genutzt werden kann.",
  error:
    "PawnIO ist installiert, aber der Treiber läuft nicht. Oft hilft ein Neustart; sonst blockiert ihn eventuell die Speicher-Integrität (Kernisolierung) oder ein Virenschutz.",
};

/** Für mock-temps: Zustand des Treibers (wie ihn cpu_temp.rs sehen würde).
 *  „admin“ heisst: installiert, aber ohne Adminrechte – mit ?admin=1 ist der Sensor lesbar. */
export function mockPawnioState(): PawnioState {
  if (state === "admin" && params.get("admin") === "1") return "ready";
  // Nach einer Installation im Mock ohne Adminrechte (wie das echte Backend)
  if (state === "ready" && installedHere && params.get("admin") !== "1") return "admin";
  return state;
}


export async function pawnioStatus(): Promise<PawnioStatus> {
  await delay(80);
  const state = mockPawnioState();
  const installed = state !== "missing";
  return {
    state,
    version: installed && state !== "busy" ? "2.2.0" : null,
    installedBySysconf: bySysconf,
    message: MESSAGES[state] ?? null,
    localInstaller: params.get("pawnio-local") === "1",
    pinnedVersion: "2.2.0",
    uninstallAvailable: installed && state !== "busy",
  };
}

export async function pawnioInstall(local: boolean): Promise<PawnioResult> {
  if (state === "busy" && start !== "busy") throw "Es läuft bereits eine PawnIO-Aktion.";
  state = "busy";
  cancelled = false;
  const total = 3_410_960;
  // Herunterladen (lokal: entfällt)
  if (!local) {
    for (let done = 0; done < total; done += 340_000) {
      await delay(120);
      if (cancelled) {
        state = "missing";
        throw "Abgebrochen.";
      }
      events.pawnioProgress.emit({ phase: "download", done, total });
    }
  }
  events.pawnioProgress.emit({ phase: "verify", done: 0, total: null });
  await delay(400);
  if (fail === "hash") {
    state = "missing";
    throw local
      ? "Die Datei stimmt nicht mit der erwarteten überein: Die lokale PawnIO_setup.exe ist nicht die geprüfte Version 2.2.0."
      : "Die Datei stimmt nicht mit der erwarteten überein.";
  }
  events.pawnioProgress.emit({ phase: "install", done: 0, total: null });
  await delay(1200);
  if (fail === "uac") {
    state = "missing";
    return { outcome: "cancelled", message: "Abgebrochen." };
  }
  if (fail === "code") {
    state = "missing";
    return { outcome: "failed", message: "Die Installation ist gescheitert (Fehlercode 1603)." };
  }
  bySysconf = true;
  state = "ready";
  installedHere = true;
  return { outcome: "done", message: "PawnIO ist installiert." };
}

export async function pawnioCancel(): Promise<void> {
  cancelled = true;
}

export async function pawnioUninstall(): Promise<PawnioResult> {
  state = "busy";
  events.pawnioProgress.emit({ phase: "uninstall", done: 0, total: null });
  await delay(1000);
  state = "missing";
  bySysconf = false;
  return { outcome: "done", message: "PawnIO wurde entfernt." };
}

export async function pawnioOpenInfo(): Promise<void> {
  window.open("https://pawnio.eu/", "_blank", "noopener");
}
