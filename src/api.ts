// Brücke zum Rust-Backend. Läuft die Seite im normalen Browser (ohne
// Tauri), werden automatisch Mock-Daten verwendet (siehe mock.ts).
import type { LinkInfo, LinkOpened } from "./setuptypes";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { events } from "./events";
import * as mock from "./mock";
import type { UpdateDownloadResult, UpdateInfo, UpdateProgress } from "./update";
import type { UninstallPreview, UninstallResult } from "./uninstallutil";
import type { FwPlan, FwResult, OutputChunk, SysfilesResult, TempPreview, TempResult } from "./repairutil";
import type { BatteryInfo, DiskHealth, HardwareInfo, Program, StorageInfo, SystemInfo, Val } from "./infotypes";
import type { PawnioProgress, PawnioResult, PawnioStatus, SmartDetails, TempsRequest, TempsSnapshot } from "./temptypes";
import type { CheckRun, CoolingAvailability, CoolingState, Finding, JobInfo, LastResult } from "./checktypes";
import type { ApplyResult, PerfProgress, PerfState, Plan, PlanRequest } from "./perftypes";
import type { Ack, ImportResult, Preset, PresetInfo, PresetSelection, SetupPlan, SetupProgress, SetupRequest, SetupResult, SetupState, UpdateResult } from "./setuptypes";
import type {
  ActionId,
  AdapterInfo,
  AppConfig,
  ConfigLoadResult,
  LanFinishedEvent,
  LanHostEvent,
  LanProgressEvent,
  MonitorStatus,
  MonitorTarget,
  MonitorUpdate,
  PingResult,
  ResolveResult,
  ScanStarted,
  WolResult,
  DnsRequest,
  DnsResponse,
  FinishedEvent,
  NeighborEntry,
  NetCommand,
  OutputEvent,
  PortTestRequest,
  PortTestResponse,
  PublicIp,
  RouteEntry,
  StartedEvent,
  StepEvent,
  WifiInfo,
  WifiConnectRequest,
  WifiProfile,
  WifiScanResult,
  TrafficSample,
  Connection,
  AutostartStatus,
  IpProfileEvent,
  IpProfilePreview,
  WindowsVersion,
  DataLocation,
} from "./types";

/** true, wenn wir in der echten Tauri-App laufen. */
export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Einmal beim Start aufrufen: Tauri-Events an unseren Verteiler anschliessen. */
export async function initBackend(): Promise<void> {
  if (!isTauri) {
    console.info("[Sys-Conf] Keine Tauri-API gefunden – Mock-Modus aktiv (Galerie: ?gallery=1).");
    return;
  }
  await Promise.all([
    listen<StartedEvent>("cmd-started", (e) => events.started.emit(e.payload)),
    listen<StepEvent>("cmd-step", (e) => events.step.emit(e.payload)),
    listen<OutputEvent>("cmd-output", (e) => events.output.emit(e.payload)),
    listen<FinishedEvent>("cmd-finished", (e) => events.finished.emit(e.payload)),
    listen<MonitorUpdate>("monitor-update", (e) => events.monitor.emit(e.payload)),
    listen<LanHostEvent>("lan-host", (e) => events.lanHost.emit(e.payload)),
    listen<LanProgressEvent>("lan-progress", (e) => events.lanProgress.emit(e.payload)),
    listen<LanFinishedEvent>("lan-finished", (e) => events.lanFinished.emit(e.payload)),
    listen<IpProfileEvent>("ip-profile", (e) => events.ipProfile.emit(e.payload)),
    listen<boolean>("compact-changed", (e) => events.compact.emit(e.payload)),
    listen<PawnioProgress>("pawnio-progress", (e) => events.pawnioProgress.emit(e.payload)),
    listen<PerfProgress>("perf-progress", (e) => events.perfProgress.emit(e.payload)),
    listen<SetupProgress>("setup-progress", (e) => events.setupProgress.emit(e.payload)),
    listen<UpdateProgress>("update-progress", (e) => events.updateProgress.emit(e.payload)),
    listen<string>("uninstall-progress", (e) => events.uninstallProgress.emit(e.payload)),
    listen<OutputChunk>("repair-output", (e) => events.repairOutput.emit(e.payload)),
    listen<null>("repair-close-warning", () => events.repairCloseWarning.emit()),
  ]);
}

export const backend = {
  getAdapters: (): Promise<AdapterInfo[]> =>
    isTauri ? invoke<AdapterInfo[]>("get_adapters") : mock.getAdapters(),

  getHostname: (): Promise<string> =>
    isTauri ? invoke<string>("get_hostname") : mock.getHostname(),

  isAdmin: (): Promise<boolean> => (isTauri ? invoke<boolean>("is_admin") : mock.isAdmin()),

  /** Als Administrator neu starten; `view` = Ansicht, auf der die neue Instanz landet. */
  restartAsAdmin: (view?: string): Promise<void> =>
    isTauri ? invoke<void>("restart_as_admin", { view: view ?? null }) : mock.restartAsAdmin(view),

  /** Start-Ansicht aus der Befehlszeile (nach dem Neustart als Admin), sonst null */
  getStartView: (): Promise<string | null> => (isTauri ? invoke<string | null>("get_start_view") : mock.getStartView()),

  runCommand: (runId: number, command: NetCommand): Promise<void> =>
    isTauri ? invoke<void>("run_command", { runId, command }) : mock.runCommand(runId, command),

  /** Aktion aus der Whitelist starten – es geht nur die ID über die Brücke. */
  runAction: (runId: number, action: ActionId, adapter: string | null): Promise<void> =>
    isTauri ? invoke<void>("run_action", { runId, action, adapter }) : mock.runAction(runId, action, adapter),

  cancelCommand: (runId: number): Promise<void> =>
    isTauri ? invoke<void>("cancel_command", { runId }) : mock.cancelCommand(runId),

  // ---- Phase 2 ----
  dnsQuery: (request: DnsRequest): Promise<DnsResponse> =>
    isTauri ? invoke<DnsResponse>("dns_query", { request }) : mock.dnsQuery(request),

  portTest: (request: PortTestRequest): Promise<PortTestResponse> =>
    isTauri ? invoke<PortTestResponse>("port_test", { request }) : mock.portTest(request),

  getArpTable: (): Promise<NeighborEntry[]> =>
    isTauri ? invoke<NeighborEntry[]>("get_arp_table") : mock.getArpTable(),

  getRouteTable: (): Promise<RouteEntry[]> =>
    isTauri ? invoke<RouteEntry[]>("get_route_table") : mock.getRouteTable(),

  getWifi: (): Promise<WifiInfo[]> => (isTauri ? invoke<WifiInfo[]>("get_wifi") : mock.getWifi()),

  // ---- Phase 4a: Diagnose ----
  /** Nativer Ping über IcmpSendEcho (ohne ping.exe). Nur IPv4. */
  icmpPing: (target: string, timeoutMs: number): Promise<PingResult> =>
    isTauri ? invoke<PingResult>("icmp_ping", { target, timeoutMs }) : mock.icmpPing(target, timeoutMs),

  /** Namensauflösung über den System-Resolver, mit Zeitlimit. */
  resolveName: (name: string, timeoutMs: number): Promise<ResolveResult> =>
    isTauri ? invoke<ResolveResult>("resolve_name", { name, timeoutMs }) : mock.resolveName(name, timeoutMs),

  loadConfig: (): Promise<ConfigLoadResult> =>
    isTauri ? invoke<ConfigLoadResult>("load_config") : mock.loadConfig(),

  /** Speichert config.json (Backend prüft alles und gibt die normalisierte Fassung zurück). */
  saveConfig: (config: AppConfig): Promise<AppConfig> =>
    isTauri ? invoke<AppConfig>("save_config", { config }) : mock.saveConfig(config),

  monitorSet: (targets: MonitorTarget[], intervalSec: number): Promise<MonitorStatus> =>
    isTauri ? invoke<MonitorStatus>("monitor_set", { targets, intervalSec }) : mock.monitorSet(targets, intervalSec),

  monitorStart: (): Promise<MonitorStatus> =>
    isTauri ? invoke<MonitorStatus>("monitor_start") : mock.monitorStart(),

  monitorStop: (): Promise<MonitorStatus> =>
    isTauri ? invoke<MonitorStatus>("monitor_stop") : mock.monitorStop(),

  monitorStatus: (): Promise<MonitorStatus> =>
    isTauri ? invoke<MonitorStatus>("monitor_status") : mock.monitorStatus(),

  monitorClearLog: (): Promise<void> =>
    isTauri ? invoke<void>("monitor_clear_log") : mock.monitorClearLog(),

  /** LAN-Scan: nur Adaptername + eigene Adresse – das Subnetz bestimmt das Backend. */
  lanScanStart: (scanId: number, adapter: string, address: string): Promise<ScanStarted> =>
    isTauri
      ? invoke<ScanStarted>("lan_scan_start", { scanId, adapter, address })
      : mock.lanScanStart(scanId, adapter, address),

  lanScanCancel: (): Promise<void> => (isTauri ? invoke<void>("lan_scan_cancel") : mock.lanScanCancel()),

  wolSend: (mac: string, adapter: string, address: string): Promise<WolResult> =>
    isTauri ? invoke<WolResult>("wol_send", { mac, adapter, address }) : mock.wolSend(mac, adapter, address),

  // ---- Phase 4b: WLAN ----
  /** Netze in der Umgebung (letzter Scan von Windows) */
  wifiNetworks: (interfaceId: string): Promise<WifiScanResult> =>
    isTauri ? invoke<WifiScanResult>("wifi_networks", { interfaceId }) : mock.wifiNetworks(interfaceId),

  /** Neuen Scan anstossen – die Liste ist erst nach 3–4 s aktuell */
  wifiScan: (interfaceId: string): Promise<void> =>
    isTauri ? invoke<void>("wifi_scan", { interfaceId }) : mock.wifiScan(interfaceId),

  wifiProfiles: (interfaceId: string): Promise<WifiProfile[]> =>
    isTauri ? invoke<WifiProfile[]>("wifi_profiles", { interfaceId }) : mock.wifiProfiles(interfaceId),

  /** Mit gespeichertem Profil verbinden – wartet auf das Ergebnis (max. 30 s) */
  wifiConnectProfile: (interfaceId: string, profile: string): Promise<string> =>
    isTauri
      ? invoke<string>("wifi_connect_profile", { interfaceId, profile })
      : mock.wifiConnectProfile(interfaceId, profile),

  /** Neues Profil anlegen + verbinden. `request.password` danach im Aufrufer verwerfen! */
  wifiConnect: (request: WifiConnectRequest): Promise<string> =>
    isTauri ? invoke<string>("wifi_connect", { request }) : mock.wifiConnect(request),

  wifiDisconnect: (interfaceId: string): Promise<void> =>
    isTauri ? invoke<void>("wifi_disconnect", { interfaceId }) : mock.wifiDisconnect(interfaceId),

  wifiForget: (interfaceId: string, profile: string): Promise<void> =>
    isTauri ? invoke<void>("wifi_forget", { interfaceId, profile }) : mock.wifiForget(interfaceId, profile),

  // ---- Phase 4b: Traffic + Verbindungen ----
  /** Zähler lesen, Backend rechnet die Raten seit dem letzten Aufruf */
  trafficPoll: (): Promise<TrafficSample> =>
    isTauri ? invoke<TrafficSample>("traffic_poll") : mock.trafficPoll(),

  trafficReset: (): Promise<void> => (isTauri ? invoke<void>("traffic_reset") : mock.trafficReset()),

  getConnections: (): Promise<Connection[]> =>
    isTauri ? invoke<Connection[]>("get_connections") : mock.getConnections(),

  /** Reverse-DNS für EINE Adresse (nur auf Klick) */
  reverseDns: (address: string): Promise<string | null> =>
    isTauri ? invoke<string | null>("reverse_dns", { address }) : mock.reverseDns(address),

  // ---- Phase 4c: Werkzeuge und Komfort ----
  /** Was würde das Profil ändern? (für den Bestätigungsdialog) */
  ipProfilePreview: (name: string): Promise<IpProfilePreview> =>
    isTauri ? invoke<IpProfilePreview>("ip_profile_preview", { name }) : mock.ipProfilePreview(name),

  /** Profil anwenden – nur der NAME geht ans Backend, das Profil liest es aus config.json */
  ipProfileApply: (runId: number, name: string): Promise<void> =>
    isTauri ? invoke<void>("ip_profile_apply", { runId, name }) : mock.ipProfileApply(runId, name),

  ipProfileKeep: (): Promise<void> => (isTauri ? invoke<void>("ip_profile_keep") : mock.ipProfileKeep()),

  ipProfileRevert: (): Promise<void> => (isTauri ? invoke<void>("ip_profile_revert") : mock.ipProfileRevert()),

  /**
   * Kompaktmodus: das Backend schaltet das Fenster um (Grösse, immer im Vordergrund).
   * `view` wählt die Fenstergrösse (Netz oder Temps); bei schon aktivem Kompaktmodus ändert
   * sich nur die Grösse.
   */
  setCompact: (enabled: boolean, view: "net" | "temps" = "net"): Promise<boolean> =>
    isTauri ? invoke<boolean>("set_compact", { enabled, view }) : mock.setCompact(enabled, view),

  getCompact: (): Promise<boolean> => (isTauri ? invoke<boolean>("get_compact") : mock.getCompact()),

  autostartGet: (): Promise<AutostartStatus> =>
    isTauri ? invoke<AutostartStatus>("autostart_get") : mock.autostartGet(),

  autostartSet: (enabled: boolean): Promise<AutostartStatus> =>
    isTauri ? invoke<AutostartStatus>("autostart_set", { enabled }) : mock.autostartSet(enabled),

  // ---- Sys-Conf Etappe 0 ----
  /** Windows-Version (zuverlässig über RtlGetVersion) */
  getWindowsVersion: (): Promise<WindowsVersion> =>
    isTauri ? invoke<WindowsVersion>("get_windows_version") : mock.getWindowsVersion(),

  /** Wo liegen die Daten? (portabel neben der .exe oder %APPDATA%\Sys-Conf) */
  getDataLocation: (): Promise<DataLocation> =>
    isTauri ? invoke<DataLocation>("get_data_location") : mock.getDataLocation(),

  /** Datenordner im Explorer öffnen (Pfad bestimmt nur das Backend) */
  openDataFolder: (): Promise<void> => (isTauri ? invoke<void>("open_data_folder") : mock.openDataFolder()),

  /** Release-Seite im Standardbrowser (Backend erlaubt nur github.com/<repo>/releases…) */
  openReleasePage: (url: string): Promise<void> =>
    isTauri ? invoke<void>("open_release_page", { url }) : mock.openReleasePage(url),

  /** Etappe 7: neueste Version – fragt das Backend ab (update.rs), nicht mehr das WebView */
  updateCheck: (): Promise<UpdateInfo> => (isTauri ? invoke<UpdateInfo>("update_check") : mock.updateCheck()),
  /** Neueste Version in den Download-Ordner laden. Keine Argumente: Adresse/Name bestimmt das Backend. */
  updateDownload: (): Promise<UpdateDownloadResult> => (isTauri ? invoke<UpdateDownloadResult>("update_download") : mock.updateDownload()),
  updateCancel: (): Promise<void> => (isTauri ? invoke<void>("update_cancel") : mock.updateCancel()),
  updateOpenFolder: (): Promise<void> => (isTauri ? invoke<void>("update_open_folder") : mock.updateOpenFolder()),

  /** Etappe 7: Sys-Conf entfernen. Vorschau = feste Liste des Backends (uninstall.rs) */
  uninstallPreview: (): Promise<UninstallPreview> => (isTauri ? invoke<UninstallPreview>("uninstall_preview") : mock.uninstallPreview()),
  /** Nur zwei Häkchen – kein Pfad, keine Liste vom Frontend */
  uninstallRun: (pawnio: boolean, backup: boolean): Promise<UninstallResult> =>
    isTauri ? invoke<UninstallResult>("uninstall_run", { pawnio, backup }) : mock.uninstallRun(pawnio, backup),
  /** Sys-Conf beenden (danach löscht das Backend die WebView2-Daten und startet den Deinstaller) */
  uninstallFinish: (): Promise<void> => (isTauri ? invoke<void>("uninstall_finish") : mock.uninstallFinish()),
  uninstallOpenFolder: (): Promise<void> => (isTauri ? invoke<void>("uninstall_open_folder") : mock.uninstallOpenFolder()),

  // ---- Etappe 7: Reparaturen in Checks (checks/repair.rs) – nur Häkchen, nie Pfade/Argumente ----
  repairTempScan: (): Promise<TempPreview> => (isTauri ? invoke<TempPreview>("repair_temp_scan") : mock.repairTempScan()),
  /** ack = Pflicht-Häkchen „Wird endgültig gelöscht“, recycle = eigenes Häkchen Papierkorb */
  repairTempRun: (ack: boolean, recycle: boolean): Promise<TempResult> =>
    isTauri ? invoke<TempResult>("repair_temp_run", { ack, recycle }) : mock.repairTempRun(ack, recycle),
  repairFirewallPreview: (): Promise<FwPlan> => (isTauri ? invoke<FwPlan>("repair_firewall_preview") : mock.repairFirewallPreview()),
  /** Keine Argumente: welche Profile eingeschaltet werden, plant das Backend frisch */
  repairFirewallRun: (): Promise<FwResult> => (isTauri ? invoke<FwResult>("repair_firewall_run") : mock.repairFirewallRun()),
  repairSysfilesRun: (): Promise<SysfilesResult> => (isTauri ? invoke<SysfilesResult>("repair_sysfiles_run") : mock.repairSysfilesRun()),
  /** Wirkt erst nach DISM – ein laufendes Programm wird nie beendet */
  repairSysfilesCancel: (): Promise<void> => (isTauri ? invoke<void>("repair_sysfiles_cancel") : mock.repairSysfilesCancel()),
  repairQuit: (): Promise<void> => (isTauri ? invoke<void>("repair_quit") : mock.repairQuit()),

  // ---- Etappe 1: Modul Infos (nur lesen; das Backend liest erst, wenn ein Reiter es braucht) ----
  infoSystem: (): Promise<SystemInfo> => (isTauri ? invoke<SystemInfo>("info_system") : mock.infoSystem()),

  infoHardware: (): Promise<HardwareInfo> => (isTauri ? invoke<HardwareInfo>("info_hardware") : mock.infoHardware()),

  infoStorage: (): Promise<StorageInfo> => (isTauri ? invoke<StorageInfo>("info_storage") : mock.infoStorage()),

  /** Langsam (PowerShell Get-PhysicalDisk) – getrennt, damit der Reiter nicht wartet */
  infoDiskHealth: (): Promise<DiskHealth[]> => (isTauri ? invoke<DiskHealth[]>("info_disk_health") : mock.infoDiskHealth()),

  infoBattery: (): Promise<BatteryInfo> => (isTauri ? invoke<BatteryInfo>("info_battery") : mock.infoBattery()),

  /** Schnell: Hat das Gerät einen Akku? (Reiter „Akku“ und Übersichtskarte) */
  infoBatteryPresent: (): Promise<boolean> => (isTauri ? invoke<boolean>("info_battery_present") : mock.infoBatteryPresent()),

  infoSoftware: (): Promise<Program[]> => (isTauri ? invoke<Program[]>("info_software") : mock.infoSoftware()),

  /** Bericht speichern: nativer Speichern-Dialog, Backend schreibt atomar (.html/.txt).
   *  null = abgebrochen. */
  reportSave: (format: "html" | "txt", fileName: string, content: string): Promise<{ path: string } | null> =>
    isTauri ? invoke<{ path: string } | null>("report_save", { format, fileName, content }) : mock.reportSave(format, fileName, content),

  /** Zuletzt gespeicherten Bericht bzw. seinen Ordner öffnen (Pfad kennt nur das Backend) */
  reportOpen: (folder: boolean): Promise<void> => (isTauri ? invoke<void>("report_open", { folder }) : mock.reportOpen(folder)),

  // --- Modul Temps (Etappe 2) ---
  /** Eine Messrunde. keep = Sitzung offen halten (nur die sichtbare Seite Temps). */
  tempsRead: (request: TempsRequest): Promise<TempsSnapshot> =>
    isTauri ? invoke<TempsSnapshot>("temps_read", { request }) : mock.tempsRead(request),
  /** Seite Temps nicht mehr sichtbar: PDH-Abfragen schliessen, NVML entladen. */
  tempsRelease: (): Promise<void> => (isTauri ? invoke<void>("temps_release") : mock.tempsRelease()),
  /** SMART-Details eines physischen Laufwerks (Infos → Laufwerke, Bericht). */
  smartDetails: (index: number): Promise<Val<SmartDetails>> =>
    isTauri ? invoke<Val<SmartDetails>>("smart_details", { index }) : mock.smartDetails(index),

  // --- PawnIO (optional, nur auf ausdrücklichen Klick) ---
  /** Zustand: installiert? nutzbar? Neustart nötig? */
  pawnioStatus: (): Promise<PawnioStatus> => (isTauri ? invoke<PawnioStatus>("pawnio_status") : mock.pawnioStatus()),
  /** Offiziellen Installer herunterladen (local = PawnIO_setup.exe neben sys-conf.exe),
   *  prüfen (SHA-256 + Signatur) und mit UAC starten. URL/Pfad kennt nur das Backend. */
  pawnioInstall: (local: boolean): Promise<PawnioResult> =>
    isTauri ? invoke<PawnioResult>("pawnio_install", { local }) : mock.pawnioInstall(local),
  pawnioCancel: (): Promise<void> => (isTauri ? invoke<void>("pawnio_cancel") : mock.pawnioCancel()),
  pawnioUninstall: (): Promise<PawnioResult> => (isTauri ? invoke<PawnioResult>("pawnio_uninstall") : mock.pawnioUninstall()),
  /** Offizielle Seite (pawnio.eu) im Browser – feste Adresse im Backend */
  pawnioOpenInfo: (): Promise<void> => (isTauri ? invoke<void>("pawnio_open_info") : mock.pawnioOpenInfo()),

  // --- Modul Checks (Etappe 3, nur lesen) ---
  /** Liste der Prüfungen (feste Reihenfolge im Backend) */
  checksJobs: (): Promise<JobInfo[]> => (isTauri ? invoke<JobInfo[]>("checks_jobs") : mock.checksJobs()),
  /** Eine Prüfung ausführen (eigener Thread + Zeitlimit im Backend). Leer = trifft nicht zu. */
  checksRun: (id: string): Promise<Finding[]> => (isTauri ? invoke<Finding[]>("checks_run", { id }) : mock.checksRun(id)),
  /** Windows-Stelle öffnen – nur eine ID aus der festen Liste (checks/open.rs) */
  checksOpen: (id: string): Promise<void> => (isTauri ? invoke<void>("checks_open", { id }) : mock.checksOpen(id)),
  /** Webseiten/Store-Seiten aus der festen Liste (links.rs, Regel 21): Adressen nur zur Anzeige */
  linksList: (): Promise<LinkInfo[]> => (isTauri ? invoke<LinkInfo[]>("links_list") : mock.linksList()),
  /** Ziel öffnen – nur die ID; nie mit Adminrechten (erhöht: über den Explorer oder gar nicht) */
  linkOpen: (id: string): Promise<LinkOpened> => (isTauri ? invoke<LinkOpened>("link_open", { id }) : mock.linkOpen(id)),
  /** Letztes Ergebnis DIESES Geräts (gebunden an die MachineGuid, nie das eines anderen PCs) */
  checksLoadLast: (): Promise<LastResult> => (isTauri ? invoke<LastResult>("checks_load_last") : mock.checksLoadLast()),
  checksSaveLast: (run: CheckRun): Promise<void> => (isTauri ? invoke<void>("checks_save_last", { run }) : mock.checksSaveLast(run)),
  /** Nur im Browser-Mock: Prüfung beim Öffnen gleich starten (?checks=running) */
  checksMockAutostart: (): boolean => (isTauri ? false : mock.checksMockAutostart()),

  // ---- Etappe 4: Leistung (einziger Schreibweg: Plan → Sheet → Anwenden) ----
  /** Alles lesen, was Sys-Conf verwaltet – ändert nichts */
  perfState: (): Promise<PerfState> => (isTauri ? invoke<PerfState>("perf_state") : mock.perfState()),
  /** Vorschau planen (nur IDs + erlaubte Werte oder Snapshot-ID) – ändert nichts */
  perfPlan: (request: PlanRequest): Promise<Plan> => (isTauri ? invoke<Plan>("perf_plan", { request }) : mock.perfPlan(request)),
  /** Den gezeigten Plan ausführen – es geht nur seine ID über die Brücke */
  perfApply: (planId: number): Promise<ApplyResult> => (isTauri ? invoke<ApplyResult>("perf_apply", { planId }) : mock.perfApply(planId)),
  /** Zwischen zwei Einstellungen anhalten */
  perfCancel: (): Promise<void> => (isTauri ? invoke<void>("perf_cancel") : mock.perfCancel()),

  // ---- Etappe 5: Einrichten (Vormerken → Plan → Sheet → Anwenden; Presets merken nur vor) ----
  /** Apps der Liste, winget, Programme, Protokoll, Presets lesen – ändert nichts */
  setupState: (): Promise<SetupState> => (isTauri ? invoke<SetupState>("setup_state") : mock.setupState()),
  /** Vorschau planen (nur IDs + erlaubte Werte) – ändert nichts */
  setupPlan: (request: SetupRequest): Promise<SetupPlan> => (isTauri ? invoke<SetupPlan>("setup_plan", { request }) : mock.setupPlan(request)),
  /** Den gezeigten Plan ausführen – nur seine ID und die Häkchen gehen über die Brücke */
  setupApply: (planId: number, ack: Ack): Promise<SetupResult> => (isTauri ? invoke<SetupResult>("setup_apply", { planId, ack }) : mock.setupApply(planId, ack)),
  /** Nach dem laufenden Schritt anhalten (nie mitten in einer Installation) */
  setupCancel: (): Promise<void> => (isTauri ? invoke<void>("setup_cancel") : mock.setupCancel()),
  /** Windows Update: ausstehende Updates suchen – nur lesen, nur auf Klick */
  setupUpdatesSearch: (): Promise<UpdateResult> => (isTauri ? invoke<UpdateResult>("setup_updates_search") : mock.setupUpdatesSearch()),
  setupUpdatesCancel: (): Promise<void> => (isTauri ? invoke<void>("setup_updates_cancel") : mock.setupUpdatesCancel()),
  /** Preset laden – zum Vormerken, führt nie etwas aus */
  setupPresetLoad: (file: string): Promise<Preset> => (isTauri ? invoke<Preset>("setup_preset_load", { file }) : mock.setupPresetLoad(file)),
  /** Preset-Datei wählen, prüfen, in den Preset-Ordner kopieren (null = abgebrochen) */
  setupPresetImport: (): Promise<ImportResult | null> => (isTauri ? invoke<ImportResult | null>("setup_preset_import") : mock.setupPresetImport()),
  /** Vorgemerktes als Preset speichern; Fehler „EXISTS:…“ = Datei vorhanden (nachfragen) */
  setupPresetSave: (name: string, description: string, selection: PresetSelection, overwrite: boolean): Promise<PresetInfo> =>
    isTauri ? invoke<PresetInfo>("setup_preset_save", { name, description, selection, overwrite }) : mock.setupPresetSave(name, description, selection, overwrite),

  // --- Kühlungs-Check (nur auf ausdrücklichen Klick) ---
  coolingStatus: (): Promise<CoolingAvailability> => (isTauri ? invoke<CoolingAvailability>("cooling_status") : mock.coolingStatus()),
  coolingStart: (minutes: number): Promise<void> => (isTauri ? invoke<void>("cooling_start", { minutes }) : mock.coolingStart(minutes)),
  /** Zustand ab Messung `since` – hält den Watchdog im Backend wach (sonst Stopp nach 5 s) */
  coolingPoll: (since: number): Promise<CoolingState | null> => (isTauri ? invoke<CoolingState | null>("cooling_poll", { since }) : mock.coolingPoll(since)),
  /** Sofort stoppen: "user" | "hidden" | "closing" */
  /** Nur im Browser-Mock: Kühlungs-Check beim Öffnen gleich starten (?cooling=running) */
  coolingMockAutostart: (): boolean => (isTauri ? false : mock.mockCoolingAutostart()),
  coolingStop: (reason: "user" | "hidden" | "closing"): Promise<void> => (isTauri ? invoke<void>("cooling_stop", { reason }) : mock.coolingStop(reason)),

  /** Öffentliche IP über ipify.org – nur auf ausdrücklichen Klick aufrufen! */
  getPublicIp: (): Promise<PublicIp> => (isTauri ? fetchPublicIp() : mock.getPublicIp()),
};

/**
 * Öffentliche IP direkt aus dem WebView abfragen (HTTPS). Vorteil: kein
 * HTTP-/TLS-Crate im Backend nötig, und WebView2 nutzt automatisch den
 * Windows-Proxy (wichtig in Firmennetzen). Erlaubt in der CSP (tauri.conf.json).
 */
async function fetchPublicIp(): Promise<PublicIp> {
  const get = async (url: string, re: RegExp): Promise<string | null> => {
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 6000);
    try {
      const res = await fetch(url, { signal: ctrl.signal, cache: "no-store" });
      if (!res.ok) return null;
      const text = (await res.text()).trim();
      return re.test(text) ? text : null; // nur echte IPs anzeigen
    } catch {
      return null;
    } finally {
      clearTimeout(timer);
    }
  };
  const [ipv4, ipv6] = await Promise.all([
    get("https://api.ipify.org", /^\d{1,3}(\.\d{1,3}){3}$/),
    get("https://api6.ipify.org", /^[0-9a-fA-F:]+$/),
  ]);
  if (!ipv4 && !ipv6) {
    throw "Die öffentliche IP konnte nicht ermittelt werden (keine Internetverbindung oder ipify.org blockiert).";
  }
  return { ipv4, ipv6 };
}

/** Fehler aus invoke() (meist ein String vom Backend) lesbar machen. */
export function errorText(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}
