// Update von Sys-Conf: Prüfung (beim Start höchstens 1× pro 24 h oder auf Klick), Hinweis
// „[UPDATE v0.x.y]“ in der Statusleiste (führt zur Karte „Updates“ in den Einstellungen)
// und der Download-Zustand der Karte.
//
// Abfrage und Download macht das BACKEND (update.rs, Regel 24) – hier wird nur gesteuert.
// Sys-Conf lädt nie von selbst herunter: Herunterladen gibt es nur auf Klick.
import { backend, errorText } from "../api";
import { events } from "../events";
import { nav } from "../nav";
import { settings } from "../settings";
import { isNewer, isReleaseUrl, updateSummary, type UpdateDownloadResult, type UpdateInfo, type UpdateProgress } from "../update";
import { prefs } from "./dom";
import { setUpdateIndicator, status } from "./statusbar";

const DAY_MS = 24 * 60 * 60 * 1000;
const KEY_LAST = "updateLastCheck";
const KEY_FOUND = "updateFound";

interface Found {
  version: string;
  url: string;
}

/** Zustand der Karte „Updates“ (überlebt das Neuzeichnen der Karte). */
export interface UpdateUi {
  info: UpdateInfo | null;
  error: string | null;
  checking: boolean;
  /** Download läuft: Fortschritt (null = noch keine Zahl) */
  downloading: UpdateProgress | null | false;
  result: UpdateDownloadResult | null;
  downloadError: string | null;
}

export const updateUi: UpdateUi = { info: null, error: null, checking: false, downloading: false, result: null, downloadError: null };
const listeners = new Set<() => void>();
export function onUpdateUi(fn: () => void): void {
  listeners.add(fn);
}
const changed = () => {
  for (const fn of listeners) fn();
};

events.updateProgress.on((p) => {
  if (updateUi.downloading === false) return;
  updateUi.downloading = p;
  changed();
});

/** Zuletzt gefundene neuere Version (bleibt bis zum nächsten Check gespeichert) */
function loadFound(): Found | null {
  try {
    const f = JSON.parse(prefs.get(KEY_FOUND, "null")) as Found | null;
    if (f && typeof f.version === "string" && typeof f.url === "string" && isReleaseUrl(f.url) && isNewer(f.version, __APP_VERSION__)) return f;
  } catch {
    /* kaputt → ignorieren */
  }
  return null;
}

function show(found: Found | null): void {
  setUpdateIndicator(found ? { text: `[UPDATE v${found.version}]`, title: "Zur Karte „Updates“ in den Einstellungen", onclick: () => nav.showUpdates() } : null);
}

export async function openRelease(url: string): Promise<void> {
  try {
    await backend.openReleasePage(url);
    status("Release-Seite geöffnet", "ok");
  } catch (e) {
    status(errorText(e), "error");
  }
}

/** Zeitpunkt der letzten Prüfung (ms) oder 0 */
export function lastCheck(): number {
  const n = Number(prefs.get(KEY_LAST, "0"));
  return Number.isFinite(n) ? n : 0;
}

/**
 * Jetzt prüfen. `manual = true`: Ergebnis/Fehler als Meldung (Einstellungen).
 * Automatisch: Fehler (offline, Limit, noch kein Release) werden still ignoriert.
 */
export async function checkForUpdates(manual: boolean): Promise<{ text: string; ok: boolean }> {
  updateUi.checking = true;
  updateUi.error = null;
  changed();
  try {
    const info = await backend.updateCheck();
    prefs.set(KEY_LAST, String(Date.now()));
    updateUi.info = info;
    if (info.newer) {
      const found = { version: info.latest, url: info.releaseUrl };
      prefs.set(KEY_FOUND, JSON.stringify(found));
      show(found);
      if (!manual) status(`Update verfügbar: v${info.latest}`, "ok");
    } else {
      prefs.set(KEY_FOUND, "null");
      show(null);
    }
    const s = updateSummary(info);
    return { text: s.text, ok: s.kind !== "warn" };
  } catch (e) {
    updateUi.error = errorText(e);
    return { text: updateUi.error, ok: false };
  } finally {
    updateUi.checking = false;
    changed();
  }
}

/** Herunterladen (nur auf Klick). Das Backend fragt selbst noch einmal ab und prüft alles. */
export async function downloadUpdate(): Promise<void> {
  if (updateUi.downloading !== false) return;
  updateUi.downloading = null;
  updateUi.result = null;
  updateUi.downloadError = null;
  changed();
  try {
    const r = await backend.updateDownload();
    updateUi.result = r;
    status(r.message, r.outcome === "done" ? "ok" : r.outcome === "cancelled" ? "info" : "error");
  } catch (e) {
    updateUi.downloadError = errorText(e);
    status(updateUi.downloadError, "error");
  } finally {
    updateUi.downloading = false;
    changed();
  }
}

export function cancelDownload(): void {
  void backend.updateCancel().catch(() => {});
}

/** Beim Start: gemerkten Hinweis zeigen und ggf. still prüfen (max. 1× pro 24 h). */
export function initUpdates(): void {
  show(loadFound());
  if (!settings.updateCheck) return;
  const last = lastCheck();
  if (Date.now() - last < DAY_MS && last <= Date.now()) return;
  void checkForUpdates(false).catch(() => {
    /* automatischer Check: Fehler still ignorieren */
  });
}
