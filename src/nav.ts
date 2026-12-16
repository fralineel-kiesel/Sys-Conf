// Navigation zwischen Ansichten, ohne dass sich die Module gegenseitig importieren
// (sonst entstehen Import-Schleifen). main.ts, tests.ts und ping.ts tragen hier
// beim Start ihre Funktionen ein.
import type { ModuleId, ViewId } from "./settings";

export const nav = {
  show: (_view: ViewId): void => {},
  /** Offenes Modul (für „Als Administrator neu starten“: dort weitermachen) */
  current: (): ModuleId | null => null,
  showTestsTab: (_tab: "ping" | "tracert" | "dns" | "port" | "health" | "monitor"): void => {},
  startPing: (_target: string): void => {},
  // Phase 4c (Befehlspalette, Werkzeuge)
  startTracert: (_target: string): void => {},
  startDns: (_name: string): void => {},
  wake: (_device: string): void => {},
  openSubnet: (_text: string): void => {},
  applyProfile: (_name: string): void => {},
  showToolsTab: (_tab: "subnet" | "profiles"): void => {},
  startHealth: (): void => {},
  // Etappe 1: Modul Infos direkt auf einem Reiter öffnen (Übersicht „Details →“)
  showInfo: (_tab: "system" | "hardware" | "drives" | "battery" | "software"): void => {},
  // Etappe 6: Übersicht „Checks starten“ – ins Modul Checks wechseln und dort die Prüfung starten
  startChecks: (): void => {},
  // Etappe 7: Statusleiste „[UPDATE …]“ → Einstellungen, Karte „Updates“
  showUpdates: (): void => {},
};

/** Zum Ping-Test springen und dort `target` anpingen (z. B. aus dem LAN-Scanner). */
export function pingHost(target: string): void {
  nav.show("tests");
  nav.showTestsTab("ping");
  nav.startPing(target);
}
