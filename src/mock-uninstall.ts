// Mock „Sys-Conf entfernen“ (Etappe 7) – führt nichts aus, liefert nur Vorschau und Ergebnis.
//   ?uninstall=installed (Standard) | loose | portable | portable-ro (Stick schreibgeschützt → Daten in %APPDATA%)
//   ?uninstall=other   lose exe neben einer installierten Sys-Conf (deren Daten bleiben)
//   ?uninstall=fail    PawnIO-Deinstallation abgebrochen (UAC) → nichts entfernt
//   PawnIO: vorhanden und von Sys-Conf installiert; ?pawnio=missing → nicht vorhanden, ?pawnio=foreign → fremd
//   ?account=other     Sys-Conf läuft unter einem anderen Konto
import { events } from "./events";
import type { UninstallPlan, UninstallPreview, UninstallResult, UninstallTarget } from "./uninstallutil";

const params = new URLSearchParams(location.search);
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

const ROAMING = "C:\\Users\\muster\\AppData\\Roaming";
const LOCAL = "C:\\Users\\muster\\AppData\\Local";
const T: Record<string, UninstallTarget> = {
  data: { id: "data", label: "Datenordner (Einstellungen, Profile, Presets, Protokoll, Daten für Rückgängig)", path: `${ROAMING}\\Sys-Conf`, when: "now" },
  temp: { id: "temp", label: "Zwischenspeicher (Downloads von PawnIO)", path: `${LOCAL}\\Temp\\Sys-Conf`, when: "now" },
  webview: { id: "webview", label: "Daten der Oberfläche (WebView2: Anzeige-Einstellungen, Cache)", path: `${LOCAL}\\app.sysconf.desktop`, when: "exit" },
};

function kind(): string {
  return params.get("uninstall") ?? "installed";
}

function mockPlan(): UninstallPlan {
  const k = kind();
  const pw = params.get("pawnio");
  const pawnio = pw === "missing" ? null : { defaultOn: pw !== "foreign", bySysconf: pw !== "foreign" };
  const base = { removeRunValue: true, pawnio, uninstaller: null as string | null, stays: [] as string[] };
  switch (k) {
    case "portable":
      return { ...base, mode: "portable", targets: [T.temp], removeRunValue: false, backupOffered: false, exitAfter: false, stays: ["Der USB-Stick bzw. Ordner E:\\Tools\\Sys-Conf (sys-conf.exe und Sys-Conf-Daten) bleibt unverändert."] };
    case "portable-ro":
      return { ...base, mode: "portable", targets: [T.data, T.temp, T.webview], backupOffered: true, exitAfter: true, stays: ["Der USB-Stick bzw. Ordner E:\\Tools\\Sys-Conf (sys-conf.exe und Sys-Conf-Daten) bleibt unverändert."] };
    case "loose":
      return { ...base, mode: "loose", targets: [T.data, T.temp, T.webview], backupOffered: true, exitAfter: true, stays: ["Die Datei sys-conf.exe in C:\\Users\\muster\\Downloads – sie kann sich nicht selbst löschen. Nach dem Beenden von Hand löschen."] };
    case "other":
      return {
        ...base,
        mode: "loose",
        targets: [],
        removeRunValue: false,
        backupOffered: false,
        exitAfter: false,
        stays: [
          "Daten der installierten Sys-Conf auf diesem PC (Datenordner, Oberfläche, Zwischenspeicher) – sie gehören zu ihr und bleiben.",
          "Autostart-Eintrag einer anderen Sys-Conf (zeigt nicht auf diese exe).",
          "Die Datei sys-conf.exe in C:\\Users\\muster\\Downloads – sie kann sich nicht selbst löschen. Nach dem Beenden von Hand löschen.",
        ],
      };
    default:
      return { ...base, mode: "installed", targets: [T.data, T.temp, T.webview], uninstaller: `${LOCAL}\\Sys-Conf\\uninstall.exe`, backupOffered: true, exitAfter: true };
  }
}

export async function uninstallPreview(): Promise<UninstallPreview> {
  await delay(200);
  const other = params.get("account") === "other";
  return { plan: mockPlan(), account: other ? "PC-042\\admin" : "PC-042\\muster", otherAccount: other ? true : false, backupFiles: 3 };
}

export async function uninstallRun(pawnio: boolean, backup: boolean): Promise<UninstallResult> {
  const p = mockPlan();
  const steps: UninstallResult["steps"] = [];
  if (pawnio && p.pawnio) {
    events.uninstallProgress.emit("PawnIO wird deinstalliert …");
    await delay(900);
    if (kind() === "fail") {
      steps.push({ label: "PawnIO", ok: false, detail: "Abgebrochen." });
      return { outcome: "aborted", message: "PawnIO wurde nicht deinstalliert (Abgebrochen.) – Sys-Conf hat sonst nichts verändert.", steps, stays: [], backupDir: null, exitAfter: false, mode: p.mode };
    }
    steps.push({ label: "PawnIO deinstalliert", ok: true, detail: "PawnIO wurde entfernt." });
  }
  let backupDir: string | null = null;
  if (backup && p.backupOffered) {
    events.uninstallProgress.emit("Presets und Protokoll werden gesichert …");
    await delay(400);
    backupDir = "C:\\Users\\muster\\Documents\\Sys-Conf Sicherung 2026-12-16";
    steps.push({ label: "Sicherung angelegt", ok: true, detail: backupDir });
  }
  if (p.removeRunValue) steps.push({ label: "Autostart-Eintrag entfernt", ok: true, detail: null });
  for (const t of p.targets.filter((t) => t.when === "now")) {
    events.uninstallProgress.emit(t.label);
    await delay(300);
    steps.push({ label: `${t.label} gelöscht`, ok: true, detail: t.path });
  }
  const message =
    p.mode === "installed"
      ? "Erledigt. Beim Beenden löscht Sys-Conf die Daten der Oberfläche und startet dann den Windows-Deinstaller."
      : p.mode === "loose"
        ? "Erledigt. Beim Beenden löscht Sys-Conf die Daten der Oberfläche. Die Datei sys-conf.exe bitte danach von Hand löschen."
        : "Erledigt. Die Spuren auf diesem PC sind entfernt, der Stick ist unverändert.";
  return { outcome: "done", message, steps, stays: p.stays, backupDir, exitAfter: p.exitAfter, mode: p.mode };
}

export async function uninstallFinish(): Promise<void> {
  console.info("[Mock] Sys-Conf würde sich jetzt beenden (und danach den Deinstaller starten).");
}

export async function uninstallOpenFolder(): Promise<void> {
  console.info("[Mock] würde den Ordner von sys-conf.exe im Explorer öffnen");
}
