// Sys-Conf entfernen (Etappe 7) – Typen wie uninstall.rs und reine, getestete Texte fürs Sheet.
// Das Frontend schickt nur zwei Häkchen (PawnIO, Sicherung) – nie einen Pfad.
import type { InstallMode } from "./update.ts";

export type UninstallWhen = "now" | "exit";

export interface UninstallTarget {
  /** "data" | "webview" | "webview-roaming" | "temp" */
  id: string;
  label: string;
  path: string;
  when: UninstallWhen;
}

export interface UninstallPlan {
  mode: InstallMode;
  targets: UninstallTarget[];
  removeRunValue: boolean;
  /** Pfad von uninstall.exe (nur „installiert“) */
  uninstaller: string | null;
  pawnio: { defaultOn: boolean; bySysconf: boolean } | null;
  backupOffered: boolean;
  stays: string[];
  exitAfter: boolean;
}

export interface UninstallPreview {
  plan: UninstallPlan;
  account: string;
  otherAccount: boolean | null;
  backupFiles: number;
}

export interface UninstallStep {
  label: string;
  ok: boolean;
  detail: string | null;
}

export interface UninstallResult {
  outcome: "done" | "aborted";
  message: string;
  steps: UninstallStep[];
  stays: string[];
  backupDir: string | null;
  exitAfter: boolean;
  mode: InstallMode;
}

/** Der wichtigste Satz im Sheet (wörtlich aus dem Auftrag). */
export const WINDOWS_STAYS =
  "Änderungen an Windows (Einstellungen, Modi, entfernte Apps, installierte Programme) bleiben. Die Daten für Rückgängig werden mit gelöscht.";

export const MODE_TEXT: Record<InstallMode, string> = {
  installed: "Installiert (mit dem Installer)",
  portable: "Portabel (Ordner Sys-Conf-Daten neben der exe, z. B. USB-Stick)",
  loose: "Lose exe (ohne Installer, Daten in %APPDATA%)",
};

/** Text des Hauptknopfs. */
export function confirmLabel(plan: UninstallPlan): string {
  const what = plan.mode === "portable" ? "Spuren entfernen" : "Entfernen";
  return plan.exitAfter ? `${what} und beenden` : what;
}

/** Was gelöscht bzw. gestartet wird – eine Zeile pro Punkt, in der Reihenfolge des Ablaufs. */
export function removeLines(p: UninstallPlan, pawnio: boolean): string[] {
  const out: string[] = [];
  if (p.pawnio && pawnio) out.push("PawnIO deinstallieren (zuerst; Windows fragt nach Adminrechten)");
  if (p.removeRunValue) out.push("Autostart-Eintrag „Sys-Conf“ (nur dieses Konto)");
  for (const t of p.targets) out.push(`${t.label}: ${t.path}${t.when === "exit" ? " – beim Beenden (vorher gesperrt)" : ""}`);
  if (p.uninstaller) out.push("Danach startet der Windows-Deinstaller von Sys-Conf: Programm, Verknüpfungen und Eintrag unter „Apps“.");
  return out;
}

/** Ist überhaupt etwas zu tun? */
export function hasWork(p: UninstallPlan, pawnio: boolean): boolean {
  return removeLines(p, pawnio).length > 0;
}

/** Was bleibt – feste Sätze + was das Backend meldet. */
export function staysLines(p: UninstallPlan, backup: boolean, account: string): string[] {
  const out = [...p.stays];
  out.push("Gespeicherte Berichte (dort, wo du sie gespeichert hast).");
  if (backup && p.backupOffered) out.push("Die Sicherungskopie von Presets und Protokoll in „Dokumente“.");
  if (p.pawnio && !p.pawnio.defaultOn) out.push("PawnIO, wenn das Häkchen aus bleibt.");
  out.push(`Daten anderer Windows-Konten (aufgeräumt wird nur ${account || "das aktuelle Konto"}).`);
  if (p.targets.some((t) => t.when === "exit"))
    out.push("Lassen sich die Daten der Oberfläche beim Beenden nicht löschen, erledigt das der Windows-Deinstaller mit „App-Daten löschen“ oder man löscht den Ordner von Hand.");
  return out;
}

/** Hinweis zum PawnIO-Häkchen. */
export function pawnioHint(p: UninstallPlan, sharedHint: string): string | null {
  if (!p.pawnio) return null;
  const base = "Kommt zuerst. Scheitert es oder brichst du die Windows-Abfrage ab, entfernt Sys-Conf nichts.";
  return p.pawnio.bySysconf ? `Sys-Conf hat PawnIO installiert. ${base}` : `PawnIO war schon vor Sys-Conf da. ${sharedHint} ${base}`;
}

/** Hinweis bei einem anderen Konto (Over-the-shoulder-UAC). */
export function accountHint(pv: UninstallPreview): string | null {
  if (pv.otherAccount !== true) return null;
  return `Sys-Conf läuft unter dem Konto ${pv.account || "eines Administrators"}, nicht unter dem angemeldeten. Entfernt werden die Spuren in DIESEM Konto.`;
}

/** Titel des Ergebnisses. */
export function resultTitle(r: UninstallResult): string {
  if (r.outcome === "aborted") return "Nichts entfernt";
  if (r.steps.some((s) => !s.ok)) return "Teilweise entfernt";
  return r.mode === "portable" ? "Spuren entfernt" : "Sys-Conf entfernt";
}
