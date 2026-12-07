// Die Module von Sys-Conf: Reihenfolge der Seitenleiste, Icons und Etappenplan.
// Reine Daten – main.ts, die Übersicht und die Platzhalter lesen hier.
import type { IconColor, IconName } from "./ui/icons";
import type { ModuleId } from "./settings";

export interface ModuleDef {
  id: ModuleId;
  label: string;
  icon: IconName;
  color: IconColor;
  /** Abschnitt in der Seitenleiste */
  group: "GERÄT" | "WERKZEUGE" | null;
  /** Etappe, in der das Modul gebaut wird (0 = vorhanden) */
  stage: number;
  /** Ein Satz: was kommt (für Platzhalter-Seite) bzw. was es kann */
  summary: string;
}

/** In dieser Reihenfolge stehen die Module in der Seitenleiste (Strg+1 … Strg+7). */
export const MODULES: ModuleDef[] = [
  { id: "overview", label: "Übersicht", icon: "home", color: "blue", group: "GERÄT", stage: 0, summary: "Die wichtigsten Infos aus allen Modulen auf einen Blick." },
  { id: "infos", label: "Infos", icon: "info", color: "blue", group: "GERÄT", stage: 1, summary: "Hard- und Software, Seriennummer, Akkuzustand und Bericht-Export." },
  { id: "temps", label: "Temps", icon: "temp", color: "red", group: "GERÄT", stage: 2, summary: "CPU-Temperatur (über PawnIO, optional per Knopfdruck installierbar), GPU und SSD." },
  { id: "net", label: "Netz", icon: "globe", color: "blue", group: "GERÄT", stage: 0, summary: "Adapter, Aktionen, Tests, Tabellen, LAN, WLAN, Traffic und Werkzeuge." },
  { id: "checks", label: "Checks", icon: "check", color: "green", group: "WERKZEUGE", stage: 3, summary: "Diagnose mit Ampel, verständlicher Erklärung und „Was tun“." },
  { id: "power", label: "Leistung", icon: "gauge", color: "orange", group: "WERKZEUGE", stage: 4, summary: "Leistungsprofile mit Snapshot und Rückgängig." },
  { id: "setup", label: "Einrichten", icon: "window", color: "blue", group: "WERKZEUGE", stage: 5, summary: "Apps entfernen, Einstellungen, Programme über winget, Updates und Presets." },
];

export const SETTINGS_MODULE: ModuleDef = {
  id: "settings",
  label: "Einstellungen",
  icon: "sliders",
  color: "gray",
  group: null,
  stage: 0,
  summary: "Darstellung, Fenster, Datenordner, Updates.",
};

export function moduleById(id: ModuleId): ModuleDef {
  return MODULES.find((m) => m.id === id) ?? SETTINGS_MODULE;
}
