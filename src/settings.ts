// Einstellungen (nur Frontend, gespeichert im localStorage des WebViews).
// Daten, die das Backend kennen muss, stehen dagegen in config.json (src/config.ts).
import { clampFont, FONT_DEFAULT, FONT_MAX, FONT_MIN } from "./design";
import { prefs } from "./ui/dom";
import { validateTarget } from "./validate";

export { FONT_DEFAULT, FONT_MAX, FONT_MIN };

/** Module in der Seitenleiste (Reihenfolge = Strg+1 … Strg+7, Einstellungen extra). */
export type ModuleId = "overview" | "infos" | "temps" | "net" | "checks" | "power" | "setup" | "settings";

/** Bereiche im Modul „Netz“ (= die Seiten von Net-Conf). */
export type NetSection = "adapters" | "actions" | "tests" | "tables" | "lan" | "wifi" | "traffic" | "tools";

/** Alles, wohin nav.show() springen kann: ein Modul oder direkt ein Netz-Bereich. */
export type ViewId = ModuleId | NetSection;

export const NET_SECTIONS: NetSection[] = ["adapters", "actions", "tests", "tables", "lan", "wifi", "traffic", "tools"];

export function isNetSection(id: string): id is NetSection {
  return (NET_SECTIONS as string[]).includes(id);
}

export interface Settings {
  /** Schriftgrösse in px (10–18), Strg +/-/0 */
  fontSize: number;
  /** Beim Start nach Updates suchen (höchstens 1× pro 24 h) */
  updateCheck: boolean;
  pingTarget: string;
  consoleLines: number;
  /** "last" = zuletzt verwendetes Modul */
  startView: ModuleId | "last";
}

export const CONSOLE_LINES = [5, 8, 12, 16];
const START_IDS: (ModuleId | "last")[] = ["last", "overview", "infos", "temps", "net", "checks", "power", "setup"];

export const DEFAULTS: Settings = {
  fontSize: FONT_DEFAULT,
  updateCheck: true,
  pingTarget: "1.1.1.1",
  consoleLines: 8,
  startView: "overview",
};

function load(): Settings {
  try {
    const raw = JSON.parse(prefs.get("settings", "{}")) as Partial<Settings>;
    const s = { ...DEFAULTS, ...raw };
    // Ungültige gespeicherte Werte durch Standardwerte ersetzen
    if (!Number.isInteger(s.fontSize) || s.fontSize < FONT_MIN || s.fontSize > FONT_MAX) s.fontSize = DEFAULTS.fontSize;
    if (typeof s.updateCheck !== "boolean") s.updateCheck = DEFAULTS.updateCheck;
    if (!CONSOLE_LINES.includes(s.consoleLines)) s.consoleLines = DEFAULTS.consoleLines;
    if (typeof s.pingTarget !== "string" || validateTarget(s.pingTarget)) s.pingTarget = DEFAULTS.pingTarget;
    if (!START_IDS.includes(s.startView)) s.startView = DEFAULTS.startView;
    return { fontSize: s.fontSize, updateCheck: s.updateCheck, pingTarget: s.pingTarget, consoleLines: s.consoleLines, startView: s.startView };
  } catch {
    return { ...DEFAULTS };
  }
}

export const settings: Settings = load();
const listeners = new Set<() => void>();

export function onSettingsChange(fn: () => void): void {
  listeners.add(fn);
}

export function updateSettings(patch: Partial<Settings>): void {
  Object.assign(settings, patch);
  prefs.set("settings", JSON.stringify(settings));
  applySettings();
  for (const fn of listeners) fn();
}

/** Einstellungen auf die Oberfläche anwenden (CSS-Variablen). */
export function applySettings(): void {
  const root = document.documentElement.style;
  root.setProperty("--fs", `${settings.fontSize}px`);
  root.setProperty("--console-lines", String(settings.consoleLines));
}

/** Schriftgrösse ändern (Strg +/-/0). Gibt die neue Grösse zurück. */
export function setFontSize(px: number): number {
  const v = clampFont(px);
  if (v !== settings.fontSize) updateSettings({ fontSize: v });
  return v;
}
