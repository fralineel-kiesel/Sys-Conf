// Update von Sys-Conf: reine Logik ohne DOM (getestet in scripts/update.test.ts und stage7.test.ts).
//
// * Seit Etappe 7 fragt das BACKEND `releases/latest` ab und lädt auf Klick herunter
//   (src-tauri/src/update.rs, WinHTTP, Regel 24). Das Frontend schickt weder Adresse noch Dateinamen.
// * Sys-Conf installiert und startet nie etwas – die Datei landet im Download-Ordner.
// * Owner/Repo stehen gleich auch in src-tauri/src/desktop.rs (REPO_OWNER/REPO_NAME).

export const REPO_OWNER = "fralineel-kiesel";
export const REPO_NAME = "sys-conf";
export const RELEASES_URL = `https://github.com/${REPO_OWNER}/${REPO_NAME}/releases`;
/** Nur zur Doku/Tests: dieselbe Adresse fragt das Backend ab (update.rs `API_URL`). */
export const LATEST_API = `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases/latest`;

export interface Version {
  major: number;
  minor: number;
  patch: number;
  /** Vorabversion, z. B. ["beta", "2"] bei 1.0.0-beta.2 (leer = finale Version) */
  pre: string[];
}

/** "v0.6.0", "0.6.0", "1.0.0-beta.2+build5" → Version (oder null) */
export function parseVersion(raw: string): Version | null {
  const m = /^v?(\d{1,6})\.(\d{1,6})\.(\d{1,6})(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/.exec(raw.trim());
  if (!m) return null;
  return { major: Number(m[1]), minor: Number(m[2]), patch: Number(m[3]), pre: m[4] ? m[4].split(".") : [] };
}

/** SemVer-Vergleich: < 0 wenn a älter ist, 0 gleich, > 0 wenn a neuer ist. */
export function compareVersions(a: Version, b: Version): number {
  for (const k of ["major", "minor", "patch"] as const) {
    if (a[k] !== b[k]) return a[k] - b[k];
  }
  // Finale Version ist neuer als jede Vorabversion (1.0.0 > 1.0.0-rc.1)
  if (!a.pre.length || !b.pre.length) return b.pre.length - a.pre.length;
  for (let i = 0; i < Math.max(a.pre.length, b.pre.length); i++) {
    const x = a.pre[i];
    const y = b.pre[i];
    if (x === undefined) return -1; // weniger Teile = älter (rc < rc.1)
    if (y === undefined) return 1;
    const nx = /^\d+$/.test(x);
    const ny = /^\d+$/.test(y);
    if (nx && ny && Number(x) !== Number(y)) return Number(x) - Number(y);
    if (nx !== ny) return nx ? -1 : 1; // Zahlen vor Text
    if (x !== y) return x < y ? -1 : 1;
  }
  return 0;
}

/** Ist `latest` neuer als `current`? Ungültige Versionen → false. */
export function isNewer(latest: string, current: string): boolean {
  const a = parseVersion(latest);
  const b = parseVersion(current);
  return a !== null && b !== null && compareVersions(a, b) > 0;
}

/** Nur https://github.com/<owner>/<repo>/releases… (gleiche Regel wie is_release_url in desktop.rs) */
export function isReleaseUrl(url: string): boolean {
  if (!url.startsWith(RELEASES_URL) || url.length > 200) return false;
  const rest = url.slice(RELEASES_URL.length);
  return (rest === "" || rest.startsWith("/")) && !rest.includes("..") && /^[A-Za-z0-9\-._/]*$/.test(rest);
}

// ---------------------------------------------------------------------------
// Etappe 7: Antworten des Backends (wie update.rs, JSON in camelCase)
// ---------------------------------------------------------------------------

export type InstallMode = "installed" | "portable" | "loose";

export interface UpdateInfo {
  current: string;
  latest: string;
  newer: boolean;
  releaseUrl: string;
  mode: InstallMode;
  assetName: string | null;
  assetSize: number | null;
  /** Warum nicht heruntergeladen werden kann (Datei fehlt, keine Prüfsumme …) */
  problem: string | null;
  /** Zwei Sätze: wie man die alte Version ersetzt */
  hint: string;
}

export interface UpdateProgress {
  done: number;
  total: number | null;
}

export interface UpdateDownloadResult {
  outcome: "done" | "cancelled" | "failed";
  message: string;
  fileName: string | null;
  hint: string | null;
}

/** Wie läuft diese Sys-Conf? (Karte „Updates“, Sheet „Sys-Conf entfernen“) */
export const MODE_LABEL: Record<InstallMode, string> = {
  installed: "installiert",
  portable: "portabel (mit Ordner Sys-Conf-Daten)",
  loose: "einzelne sys-conf.exe",
};

/** Welche Datei aus dem Release passt? (gleiche Regel wie update::asset_matches) */
export const MODE_FILE: Record<InstallMode, string> = {
  installed: "Installer (…-setup.exe)",
  portable: "portables ZIP (…_portable.zip)",
  loose: "sys-conf.exe",
};

/** Meldung aus dem Backend, wenn noch kein Release existiert (Test vergleicht mit update.rs). */
export const NO_RELEASE = "Noch kein Release veröffentlicht (Entwürfe und Vorabversionen zählen nicht).";

/** Ergebnis der Prüfung als ein Satz für Karte und Statusleiste. */
export function updateSummary(i: UpdateInfo): { kind: "ok" | "new" | "warn"; text: string } {
  if (!i.newer) return { kind: "ok", text: `Sys-Conf ist aktuell (v${i.current}, neueste: v${i.latest}).` };
  if (i.problem) return { kind: "warn", text: `Neue Version v${i.latest} – ${i.problem}` };
  return { kind: "new", text: `Neue Version v${i.latest} verfügbar.` };
}

/** Fortschritt „12.3 von 15.1 MB“ bzw. „12.3 MB“ (ohne Gesamtgrösse). */
export function progressText(p: UpdateProgress): { text: string; fraction: number | null } {
  const mb = (b: number) => (b / 1024 / 1024).toFixed(1);
  if (p.total && p.total > 0) return { text: `${mb(p.done)} von ${mb(p.total)} MB`, fraction: Math.min(1, p.done / p.total) };
  return { text: `${mb(p.done)} MB`, fraction: null };
}
