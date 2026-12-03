// Dialog "Als Administrator neu starten" – wird von mehreren Stellen genutzt.
import { backend, errorText, isTauri } from "../api";
import { nav } from "../nav";
import { confirmDialog } from "./modal";
import { status } from "./statusbar";

/**
 * Neu starten ohne weitere Rückfrage (die UAC-Abfrage von Windows ist die Bestätigung).
 * `view` = hier landet die neue Instanz (Standard: das gerade offene Modul).
 * Bricht man die UAC-Abfrage ab, läuft die App normal weiter (Meldung in der Statusleiste).
 */
export async function restartAsAdminNow(view?: string): Promise<void> {
  try {
    await backend.restartAsAdmin(view ?? nav.current() ?? undefined);
    if (!isTauri) status("Mock: Neustart als Administrator simuliert");
  } catch (err) {
    status(errorText(err), "error");
  }
}

export async function askRestartAsAdmin(reason?: string, view?: string): Promise<void> {
  const ok = await confirmDialog({
    title: "Administratorrechte benötigt",
    message:
      (reason ? reason + " " : "") +
      "Sys-Conf wird dazu als Administrator neu gestartet. Windows fragt anschliessend nach deiner Bestätigung.",
    confirmText: "Als Administrator neu starten",
  });
  if (!ok) return;
  await restartAsAdminNow(view);
}
