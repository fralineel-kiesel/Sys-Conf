// Mock für Phase 4c (IP-Profile mit Sicherheitsnetz, Kompaktmodus, Autostart,
// Update-Check) – nur im Browser.
//
//   ?fail=address  „IP-Profil anwenden“ scheitert beim Adress-Schritt → sofortige Wiederherstellung
//   ?update=new       es gibt eine neuere Version (v9.9.0), Download klappt
//   ?update=download  wie new, der Download ist langsam (Fortschritt, Abbrechen)
//   ?update=badhash   wie new, der Download scheitert an der Prüfsumme
//   ?update=nodigest  neue Version, aber GitHub liefert keine Prüfsumme → kein Download
//   ?update=none | private | offline | ratelimit   aktuell bzw. Fehlerfälle
//   (private = 404 = noch kein Release; die Installationsart folgt ?portable=1 bzw. ?mode=installed)
//   ?win=10        Windows 10 22H2 statt Windows 11 simulieren
//   ?portable=1    portabler Modus (Ordner "Sys-Conf-Daten" neben der .exe)
//   ?portable=readonly  portabler Ordner nicht beschreibbar → Rückfall auf %APPDATA%
import { events } from "./events";
import { describeProfile, normalizeSubnet } from "./ipprofile";
import { ADAPTERS } from "./mock";
import { loadConfig } from "./mock-diag";
import { maskToPrefix } from "./netutil";
import type { AdapterInfo, AutostartStatus, DataLocation, IpProfile, IpProfilePreview, WindowsVersion } from "./types";
import { isReleaseUrl, NO_RELEASE, RELEASES_URL, type InstallMode, type UpdateDownloadResult, type UpdateInfo } from "./update";

const params = new URLSearchParams(location.search);
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

// ---- IP-Profile ---------------------------------------------------------------

/** Fest eingetragene DNS-Server pro Adapter (im echten Backend: Registry) */
const dnsStatic = new Map<string, boolean>();
/** Werte, die der DHCP-Server liefern würde (Zustand beim Start). Erst beim ersten
 *  Gebrauch anlegen – mock.ts und diese Datei importieren sich gegenseitig. */
let dhcpCache: Map<string, AdapterInfo> | null = null;
const dhcpValues = () => (dhcpCache ??= new Map(ADAPTERS.map((a) => [a.id, structuredClone(a)])));

/** Aktueller Zustand eines Adapters als „Profil“ – zum Vergleichen und Wiederherstellen */
function currentOf(a: AdapterInfo): IpProfile {
  const v4 = a.ipv4[0];
  const dns = dnsStatic.get(a.id) ? a.dnsServers : [];
  return {
    name: "",
    adapter: a.name,
    mac: a.mac,
    mode: a.dhcpEnabled ? "dhcp" : "static",
    ipv4: a.dhcpEnabled ? "" : (v4?.address ?? ""),
    subnet: a.dhcpEnabled ? "" : (v4?.subnetMask ?? ""),
    gateway: a.dhcpEnabled ? "" : (a.gateways[0] ?? ""),
    dns1: dns[0] ?? "",
    dns2: dns[1] ?? "",
  };
}

const addrKey = (p: IpProfile) => (p.mode === "dhcp" ? "dhcp" : `${p.ipv4}|${normalizeSubnet(p.subnet)}|${p.gateway}`);
const dnsKey = (p: IpProfile) => (p.mode === "dhcp" && !p.dns1 ? "dhcp" : `static|${p.dns1}|${p.dns2}`);

/** Gleiche Befehle wie build_steps() in ipprofile.rs */
function steps(adapter: string, from: IpProfile, to: IpProfile): string[] {
  const q = adapter.includes(" ") ? `"${adapter}"` : adapter;
  const out: string[] = [];
  if (addrKey(from) !== addrKey(to)) {
    out.push(
      to.mode === "dhcp"
        ? `netsh interface ipv4 set address ${q} dhcp`
        : `netsh interface ipv4 set address ${q} static ${to.ipv4} ${normalizeSubnet(to.subnet)} ${to.gateway || "gateway=none"}`,
    );
  }
  if (dnsKey(from) !== dnsKey(to)) {
    if (dnsKey(to) === "dhcp") out.push(`netsh interface ipv4 set dnsservers ${q} dhcp`);
    else if (!to.dns1) out.push(`netsh interface ipv4 set dnsservers ${q} static none`);
    else {
      out.push(`netsh interface ipv4 set dnsservers ${q} static ${to.dns1} primary validate=no`);
      if (to.dns2) out.push(`netsh interface ipv4 add dnsservers ${q} ${to.dns2} index=2 validate=no`);
    }
  }
  return out;
}

/** Zustand in den Mock-Adapter schreiben (wie Windows nach netsh) */
function setAdapter(a: AdapterInfo, p: IpProfile): void {
  const dhcp = dhcpValues().get(a.id)!;
  a.dhcpEnabled = p.mode === "dhcp";
  if (p.mode === "dhcp") {
    a.ipv4 = structuredClone(dhcp.ipv4);
    a.gateways = [...dhcp.gateways];
    a.dhcpServer = dhcp.dhcpServer;
  } else {
    a.ipv4 = [{ address: p.ipv4, subnetMask: normalizeSubnet(p.subnet) }];
    a.gateways = p.gateway ? [p.gateway] : [];
    a.dhcpServer = null;
  }
  const staticDns = dnsKey(p) !== "dhcp";
  dnsStatic.set(a.id, staticDns);
  a.dnsServers = staticDns ? [p.dns1, p.dns2].filter(Boolean) : [...dhcp.dnsServers];
}

async function prepare(name: string): Promise<{ profile: IpProfile; adapter: AdapterInfo; from: IpProfile; cmds: string[] }> {
  dhcpValues(); // Ausgangszustand merken, bevor sich etwas ändert
  const { config } = await loadConfig();
  const profile = config.ipProfiles.find((p) => p.name === name);
  if (!profile) throw `IP-Profil „${name}“ wurde nicht gefunden (zuerst speichern).`;
  const adapter = ADAPTERS.find((a) => a.mac === profile.mac) ?? ADAPTERS.find((a) => !profile.mac && a.name === profile.adapter);
  if (!adapter) throw `Kein Adapter mit der MAC ${profile.mac} gefunden (Profil gehört zu „${profile.adapter}“).`;
  const from = currentOf(adapter);
  const cmds = steps(adapter.name, from, profile);
  if (!cmds.length) throw `„${adapter.name}“ hat bereits genau diese Konfiguration – nichts zu tun.`;
  return { profile, adapter, from, cmds };
}

const describeCurrent = (p: IpProfile) =>
  describeProfile(p.mode === "static" && maskToPrefix(p.subnet) === null ? { ...p, subnet: "/32" } : p);

export async function ipProfilePreview(name: string): Promise<IpProfilePreview> {
  await delay(80);
  const { profile, adapter, from, cmds } = await prepare(name);
  return { profile: profile.name, adapter: adapter.name, mac: adapter.mac, from: describeCurrent(from), to: describeProfile(profile), commands: cmds, notes: [] };
}

let busy = false;
let decide: ((keep: boolean) => void) | null = null;
let restoreId = 0xe000_0000;

/** Befehle wie im Backend nacheinander „ausführen“ (Konsole), Fehler per ?fail=… */
async function runSteps(runId: number, title: string, cmds: string[], keepGoing: boolean): Promise<boolean> {
  events.started.emit({ runId, commandLine: title });
  let failed: number | null = null;
  for (let i = 0; i < cmds.length; i++) {
    if (failed !== null && !keepGoing) break;
    if (cmds.length > 1) events.step.emit({ runId, index: i + 1, total: cmds.length, label: cmds[i], recovery: failed !== null });
    await delay(500);
    const fail = params.get("fail");
    if (fail && cmds[i].includes(fail) && title.startsWith("IP-Profil")) {
      events.output.emit({ runId, stream: "stdout", line: "Die Konfiguration ist ungültig. (Mock: ?fail=" + fail + ")" });
      failed ??= i + 1;
    }
  }
  events.finished.emit({ runId, exitCode: failed === null ? 0 : 1, cancelled: false, failedStep: failed, error: null });
  return failed === null;
}

export async function ipProfileApply(runId: number, name: string): Promise<void> {
  if (params.get("admin") !== "1") throw "Zum Anwenden eines IP-Profils werden Administratorrechte benötigt.";
  if (busy) throw "Es läuft bereits eine IP-Änderung.";
  const { profile, adapter, from, cmds } = await prepare(name);
  busy = true;
  void (async () => {
    const ok = await runSteps(runId, `IP-Profil „${profile.name}“ anwenden – Adapter "${adapter.name}"`, cmds, false);
    if (ok) setAdapter(adapter, profile);
    const revert = async (why: string) => {
      events.ipProfile.emit({ phase: "reverting", seconds: null, message: why, ok: true });
      const back = steps(adapter.name, currentOf(adapter), from);
      if (back.length) await runSteps(restoreId++, `Vorherige IP-Konfiguration wiederherstellen – Adapter "${adapter.name}"`, back, true);
      setAdapter(adapter, from);
      return `Vorherige Konfiguration wiederhergestellt: ${describeCurrent(from)}`;
    };
    if (!ok) {
      const msg = await revert("Anwenden fehlgeschlagen – vorherige Konfiguration wird wiederhergestellt …");
      events.ipProfile.emit({ phase: "reverted", seconds: null, message: `Anwenden fehlgeschlagen – ${msg}`, ok: false });
      busy = false;
      return;
    }
    events.ipProfile.emit({ phase: "pending", seconds: 30, message: describeProfile(profile), ok: true });
    const keep = await new Promise<boolean>((resolve) => {
      const timer = setTimeout(() => resolve(false), 30_000);
      decide = (k) => {
        clearTimeout(timer);
        resolve(k);
      };
    });
    decide = null;
    if (keep) {
      events.ipProfile.emit({ phase: "kept", seconds: null, message: `IP-Profil „${profile.name}“ behalten: ${describeProfile(profile)}`, ok: true });
    } else {
      const msg = await revert("Keine Bestätigung – vorherige Konfiguration wird wiederhergestellt …");
      events.ipProfile.emit({ phase: "reverted", seconds: null, message: msg, ok: true });
    }
    busy = false;
  })();
}

export async function ipProfileKeep(): Promise<void> {
  if (!decide) throw "Es wartet keine IP-Änderung auf Bestätigung.";
  decide(true);
}

export async function ipProfileRevert(): Promise<void> {
  if (!decide) throw "Es wartet keine IP-Änderung auf Bestätigung.";
  decide(false);
}

// ---- Kompaktmodus, Autostart -----------------------------------------------------

let compact = false;

export async function setCompact(enabled: boolean, view: "net" | "temps" = "net"): Promise<boolean> {
  // Im Browser lässt sich das Fenster nicht verkleinern: der Kasten (compact-sim) bekommt die Höhe der Ansicht
  document.body.classList.toggle("compact-sim-temps", enabled && view === "temps");
  const changed = compact !== enabled;
  compact = enabled;
  if (changed) events.compact.emit(compact);
  return compact;
}

export async function getCompact(): Promise<boolean> {
  return compact;
}

let autostart = false;

const portableMode = params.get("portable") === "1";

export async function autostartGet(): Promise<AutostartStatus> {
  return { supported: !portableMode, enabled: autostart && !portableMode, otherPath: false, portable: portableMode };
}

export async function autostartSet(enabled: boolean): Promise<AutostartStatus> {
  await delay(60);
  if (portableMode) throw "Im portablen Modus ist der Autostart deaktiviert.";
  autostart = enabled;
  return autostartGet();
}

// ---- Windows-Version, Datenordner (Etappe 0) --------------------------------------

export async function getWindowsVersion(): Promise<WindowsVersion> {
  if (params.get("win") === "10") {
    return { major: 10, minor: 0, build: 19045, ubr: 5131, displayVersion: "22H2", edition: "Pro", name: "Windows 10 Pro", isWin11: false, supported: true };
  }
  return { major: 10, minor: 0, build: 26100, ubr: 2605, displayVersion: "24H2", edition: "Pro", name: "Windows 11 Pro", isWin11: true, supported: true };
}

export async function getDataLocation(): Promise<DataLocation> {
  const appdata = "C:\\Users\\Benutzer\\AppData\\Roaming\\Sys-Conf";
  const stick = "E:\\Tools\\Sys-Conf-Daten";
  switch (params.get("portable")) {
    case "1":
      return { portable: true, dir: stick, notice: null, webviewDir: `${stick}\\WebView2` };
    case "readonly":
      return {
        portable: false,
        dir: appdata,
        notice: `Der Ordner „${stick}“ ist nicht beschreibbar (z. B. schreibgeschützter USB-Stick) – Sys-Conf speichert stattdessen in %APPDATA%\\Sys-Conf.`,
        webviewDir: null,
      };
    default:
      return { portable: false, dir: appdata, notice: null, webviewDir: null };
  }
}

export async function openDataFolder(): Promise<void> {
  console.info("[Mock] würde den Datenordner im Explorer öffnen");
}

// ---- Update-Check ----------------------------------------------------------------

export async function openReleasePage(url: string): Promise<void> {
  if (!isReleaseUrl(url)) throw "Diese Adresse wird aus Sicherheitsgründen nicht geöffnet.";
  console.info("[Mock] würde im Browser öffnen:", url);
}

/** Installationsart im Mock: ?portable=1 → portabel, ?mode=installed|loose, sonst installiert. */
export function mockInstallMode(): InstallMode {
  if (params.get("portable") === "1") return "portable";
  const m = params.get("mode");
  return m === "loose" ? "loose" : "installed";
}

const MOCK_HINT: Record<InstallMode, string> = {
  installed: "Sys-Conf schliessen und den Installer starten – er ersetzt die alte Version, Einstellungen und Daten bleiben. Windows fragt beim Start eventuell nach (SmartScreen), weil die Datei nicht signiert ist.",
  portable: "Sys-Conf schliessen, das ZIP entpacken und nur die neue sys-conf.exe über die alte kopieren. Den Ordner Sys-Conf-Daten daneben behalten – darin liegen Einstellungen und Profile.",
  loose: "Sys-Conf schliessen und die alte sys-conf.exe durch die neue ersetzen. Einstellungen liegen in %APPDATA%\\Sys-Conf und bleiben erhalten.",
};
const MOCK_ASSET: Record<InstallMode, string> = { installed: "Sys-Conf_9.9.0_x64-setup.exe", portable: "Sys-Conf_9.9.0_portable.zip", loose: "sys-conf.exe" };

/** Antwort von update_check simulieren (?update=…). */
export async function updateCheck(): Promise<UpdateInfo> {
  await delay(400);
  const u = params.get("update");
  const mode = mockInstallMode();
  if (u === "private") throw NO_RELEASE;
  if (u === "ratelimit") throw "GitHub-Abfragelimit erreicht – bitte später erneut versuchen.";
  if (u === "offline") throw "Der Server wurde nicht gefunden (keine Internetverbindung?).";
  const newer = u === "new" || u === "download" || u === "badhash" || u === "nodigest";
  return {
    current: __APP_VERSION__,
    latest: newer ? "9.9.0" : __APP_VERSION__,
    newer,
    releaseUrl: `${RELEASES_URL}/tag/v${newer ? "9.9.0" : __APP_VERSION__}`,
    mode,
    assetName: newer ? MOCK_ASSET[mode] : null,
    assetSize: newer ? 9_437_184 : null,
    problem: u === "nodigest" ? "GitHub liefert für diese Datei keine Prüfsumme – Sys-Conf lädt sie darum nicht herunter. Bitte von der Release-Seite laden." : null,
    hint: MOCK_HINT[mode],
  };
}

let updCancel = false;
/** Download simulieren: Fortschritt über das Event, nichts wird gespeichert. */
export async function updateDownload(): Promise<UpdateDownloadResult> {
  const u = params.get("update");
  const mode = mockInstallMode();
  updCancel = false;
  const total = 9_437_184;
  const steps = u === "download" ? 120 : 12;
  for (let i = 1; i <= steps; i++) {
    await delay(u === "download" ? 250 : 120);
    if (updCancel) return { outcome: "cancelled", message: "Abgebrochen – die Teildatei wurde gelöscht.", fileName: null, hint: null };
    events.updateProgress.emit({ done: Math.round((total * i) / steps), total });
  }
  if (u === "badhash") throw "Die heruntergeladene Datei passt nicht zur Prüfsumme von GitHub. Sie wurde gelöscht. Bitte später erneut versuchen.";
  return { outcome: "done", message: `v9.9.0 heruntergeladen: ${MOCK_ASSET[mode]} im Download-Ordner (Prüfsumme stimmt).`, fileName: MOCK_ASSET[mode], hint: MOCK_HINT[mode] };
}

export async function updateCancel(): Promise<void> {
  updCancel = true;
}

export async function updateOpenFolder(): Promise<void> {
  console.info("[Mock] würde den Download-Ordner im Explorer öffnen");
}
