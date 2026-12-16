//! Sys-Conf – Backend (Tauri v2). Das Netz-Modul entspricht Net-Conf.
//!
//! Module:
//! * `adapters` – Netzwerkadapter über die Windows-API auslesen
//! * `runner`   – Abläufe (Befehle aus der Whitelist) ausführen und streamen
//! * `actions`  – die festen Aktionen der Seite "Aktionen" (Aktions-IDs)
//! * `system`   – Hostname, Admin-Erkennung, Neustart als Admin
//! * `dns`      – DNS-Abfragen (eigener kleiner Client, wie nslookup)
//! * `porttest` – TCP-Port-Test
//! * `tables`   – ARP- und Routing-Tabelle
//! * `wifi`     – WLAN-Infos (SSID, Signal, Kanal …)
//! * `icmp`     – native Pings (IcmpSendEcho), ohne ping.exe und ohne Adminrechte
//! * `config`   – config.json (Monitor-Ziele, WoL-Geräte, IP-Profile, Tray)
//! * `paths`    – wo die Daten liegen: portabel (Sys-Conf-Daten neben der .exe) oder %APPDATA%
//! * `winver`   – Windows-Version zuverlässig (RtlGetVersion + Registry)
//! * `webview2` – Prüfung beim Start: WebView2 Runtime vorhanden? Sonst Meldung + Ende
//! * `monitor`  – Ping-Monitor im Hintergrund (läuft weiter beim Seitenwechsel)
//! * `lan`      – LAN-Scanner (SendARP, nur eigenes privates Subnetz)
//! * `wol`      – Wake-on-LAN (Magic Packet)
//! * `wifiprofile` – WLAN-Profil: Eingaben prüfen, XML bauen (ohne Windows-API, getestet)
//! * `traffic`  – Live-Traffic aus den Adapter-Zählern (GetIfTable2)
//! * `connections` – TCP/UDP-Verbindungen mit Prozess (wie netstat -ano)
//! * `ipprofile` – IP-Profile (netsh) mit Sicherheitsnetz (30 s „Behalten“)
//! * `winreg`   – kleine Registry-Helfer (nur Windows)
//! * `desktop`  – Tray-Icon, Kompaktmodus, Autostart, Release-Seite öffnen
//!
//! Modul Infos (Etappe 1, nur lesen):
//! * `val`      – Wert mit Zustand (ok / nicht verfügbar / nicht hinterlegt / nur Admin), Platzhalter-Erkennung
//! * `smbios`   – SMBIOS-Rohtabelle selbst parsen (Gerät, BIOS, Mainboard, Gehäuse, RAM-Riegel)
//! * `sysinfo`  – Reiter System (Gerät, Firmware, TPM, Windows, Aktivierung, Benutzer, Region)
//! * `hwinfo`   – Reiter Hardware (Prozessor, Arbeitsspeicher, Grafik, Bildschirme)
//! * `storage`  – Reiter Laufwerke (physische Laufwerke, Volumes; Netzlaufwerke nie abfragen)
//! * `battery`  – Reiter Akku (Kapazitäten, Zyklen, Zustand)
//! * `software` – Reiter Software (Uninstall-Schlüssel, Filter, Zusammenführen)
//! * `report`   – Bericht speichern (GetSaveFileNameW, atomar schreiben, öffnen)
//! * `ps`       – PowerShell als letzter Ausweg (nur feste Skripte, Zeitlimit)
//! * `winutil`  – kleine Helfer für die Windows-API (UTF-16, Handles)

mod actions;
mod adapters;
// Etappe 7: Installationsart (Update, Deinstallieren), gemeinsamer HTTPS-Abruf, Update
#[cfg_attr(not(windows), allow(dead_code))]
mod appmode;
#[cfg_attr(not(windows), allow(dead_code))]
mod battery;
mod checks;
mod config;
mod connections;
#[cfg_attr(not(windows), allow(dead_code))]
mod cpu_temp;
mod desktop;
mod dns;
// Modul Temps (Etappe 2): Teile nur unter Windows benutzt
#[cfg_attr(not(windows), allow(dead_code))]
mod gpu;
// Teile werden nur unter Windows benutzt (unter Linux nur Tests)
#[cfg_attr(not(windows), allow(dead_code))]
mod hwinfo;
#[cfg_attr(not(windows), allow(dead_code))]
mod http;
mod icmp;
mod ipprofile;
mod lan;
mod links;
mod monitor;
mod paths;
#[cfg_attr(not(windows), allow(dead_code))]
mod pawnio;
#[cfg_attr(not(windows), allow(dead_code))]
mod perf;
#[cfg_attr(not(windows), allow(dead_code))]
mod pdh;
mod porttest;
mod ps;
mod report;
mod runner;
#[cfg_attr(not(windows), allow(dead_code))]
mod setup;
mod sha256;
#[cfg_attr(not(windows), allow(dead_code))]
mod smart;
#[cfg_attr(not(windows), allow(dead_code))]
mod software;
// Teile werden nur unter Windows benutzt (unter Linux nur Tests)
#[cfg_attr(not(windows), allow(dead_code))]
mod smbios;
// Teile werden nur unter Windows benutzt (unter Linux nur Tests)
#[cfg_attr(not(windows), allow(dead_code))]
mod sysinfo;
#[cfg_attr(not(windows), allow(dead_code))]
mod storage;
mod system;
mod tables;
#[cfg_attr(not(windows), allow(dead_code))]
mod temps;
mod traffic;
#[cfg_attr(not(windows), allow(dead_code))]
mod uninstall;
mod update;
// Teile werden nur unter Windows benutzt (unter Linux nur Tests)
#[cfg_attr(not(windows), allow(dead_code))]
mod val;
mod wifi;
mod webview2;
mod wifiprofile;
mod winver;
mod wol;
#[cfg(windows)]
mod winreg;
#[cfg(windows)]
mod winutil;

use tauri::{Manager, RunEvent, WindowEvent};

/// Liefert alle Netzwerkadapter. `async`, damit der Aufruf nicht den
/// Hauptthread (und damit das Fenster) blockiert.
#[tauri::command]
async fn get_adapters() -> Result<Vec<adapters::AdapterInfo>, String> {
    adapters::list_adapters()
}

/// Führt eine blockierende Funktion in einem eigenen Thread-Pool aus, damit
/// lange Wartezeiten (z. B. DNS-Timeout) weder das Fenster noch andere
/// Befehle aufhalten.
pub(crate) async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("Interner Fehler: {e}"))?
}

#[tauri::command]
async fn dns_query(request: dns::DnsRequest) -> Result<dns::DnsResponse, String> {
    blocking(move || dns::query(&request)).await
}

#[tauri::command]
async fn port_test(request: porttest::PortTestRequest) -> Result<porttest::PortTestResponse, String> {
    blocking(move || porttest::run(&request)).await
}

#[tauri::command]
async fn get_arp_table() -> Result<Vec<tables::NeighborEntry>, String> {
    blocking(tables::arp_table).await
}

#[tauri::command]
async fn get_route_table() -> Result<Vec<tables::RouteEntry>, String> {
    blocking(tables::route_table).await
}

#[tauri::command]
async fn get_wifi() -> Result<Vec<wifi::WifiInfo>, String> {
    blocking(wifi::wifi_interfaces).await
}

// ---- Phase 4a: Diagnose --------------------------------------------------

/// Ein nativer Ping (ICMP) – z. B. für den Health-Check und den WoL-Check.
#[tauri::command]
async fn icmp_ping(target: String, timeout_ms: u32) -> Result<icmp::PingResult, String> {
    blocking(move || icmp::ping_target(&target, timeout_ms)).await
}

/// Namensauflösung über den System-Resolver (wie der Browser), mit Zeitlimit.
#[tauri::command]
async fn resolve_name(name: String, timeout_ms: u32) -> Result<icmp::ResolveResult, String> {
    blocking(move || icmp::resolve_system(&name, timeout_ms)).await
}

#[tauri::command]
async fn load_config() -> Result<config::LoadResult, String> {
    blocking(|| Ok(config::load())).await
}

#[tauri::command]
async fn save_config(app: tauri::AppHandle, config: config::Config) -> Result<config::Config, String> {
    let saved = blocking(move || config::save_from_frontend(&config)).await?;
    // „In den Tray minimieren“ gilt sofort
    app.state::<desktop::Desktop>().set_close_to_tray(saved.close_to_tray);
    Ok(saved)
}

/// Magic Packet über den gewählten Adapter senden.
#[tauri::command]
async fn wol_send(mac: String, adapter: String, address: String) -> Result<wol::WolResult, String> {
    blocking(move || wol::wake(&mac, &adapter, &address)).await
}

// ---- Phase 4b: WLAN, Traffic, Verbindungen ---------------------------------

#[tauri::command]
async fn wifi_networks(interface_id: String) -> Result<wifi::WifiScanResult, String> {
    blocking(move || wifi::networks(&interface_id)).await
}

#[tauri::command]
async fn wifi_scan(interface_id: String) -> Result<(), String> {
    blocking(move || wifi::scan(&interface_id)).await
}

#[tauri::command]
async fn wifi_profiles(interface_id: String) -> Result<Vec<wifi::WifiProfile>, String> {
    blocking(move || wifi::profiles(&interface_id)).await
}

#[tauri::command]
async fn wifi_connect_profile(interface_id: String, profile: String) -> Result<String, String> {
    blocking(move || wifi::connect_profile(&interface_id, &profile)).await
}

/// Neues Netz verbinden. Das Passwort steht nur in `request` und wird nach
/// Gebrauch überschrieben – nie loggen, nie in Fehlermeldungen.
#[tauri::command]
async fn wifi_connect(request: wifi::WifiConnectRequest) -> Result<String, String> {
    blocking(move || wifi::connect_new(request)).await
}

#[tauri::command]
async fn wifi_disconnect(interface_id: String) -> Result<(), String> {
    blocking(move || wifi::disconnect(&interface_id)).await
}

#[tauri::command]
async fn wifi_forget(interface_id: String, profile: String) -> Result<(), String> {
    blocking(move || wifi::forget(&interface_id, &profile)).await
}

#[tauri::command]
async fn get_connections() -> Result<Vec<connections::Connection>, String> {
    blocking(connections::list).await
}

/// Reverse-DNS für eine einzelne Adresse (nur auf Klick in "Verbindungen").
#[tauri::command]
async fn reverse_dns(address: String) -> Result<Option<String>, String> {
    blocking(move || connections::reverse(&address)).await
}

/// Hauptfenster aus tauri.conf.json erzeugen (dort "create": false).
/// Grund: Nur so lässt sich im portablen Modus der WebView2-Datenordner nach
/// `Sys-Conf-Daten\WebView2` legen – das muss feststehen, bevor der WebView startet.
fn create_main_window(app: &tauri::App) -> Result<(), String> {
    let cfg = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .cloned()
        .ok_or("Fensterkonfiguration „main“ fehlt.")?;
    let mut builder = tauri::WebviewWindowBuilder::from_config(app.handle(), &cfg).map_err(|e| e.to_string())?;
    if let Some(dir) = paths::location().webview_dir.clone() {
        builder = builder.data_directory(dir);
    }
    builder.build().map_err(|e| format!("Fenster konnte nicht erstellt werden: {e}"))?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Ohne WebView2 Runtime gäbe es kein Fenster → vorher prüfen, sonst Meldung + Ende.
    webview2::ensure_runtime_or_exit();

    let app = tauri::Builder::default()
        .manage(runner::Runner::default())
        .manage(monitor::Monitor::default())
        .manage(lan::LanScanner::default())
        .manage(traffic::Traffic::default())
        .manage(ipprofile::IpGuard::default())
        .manage(desktop::Desktop::default())
        .manage(report::ReportState::default())
        .setup(|app| {
            create_main_window(app)?;
            let handle = app.handle().clone();
            handle.state::<desktop::Desktop>().set_close_to_tray(config::load().config.close_to_tray);
            // Das Fenster startet unsichtbar (tauri.conf.json: "visible": false).
            // Mit --tray (Autostart) bleibt es im Tray – aber nur, wenn das Tray-Icon klappt.
            let tray_ok = match desktop::create_tray(&handle) {
                Ok(()) => true,
                Err(e) => {
                    eprintln!("{e}");
                    false
                }
            };
            let start_in_tray = std::env::args().any(|a| a == "--tray");
            if !(start_in_tray && tray_ok) {
                desktop::show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Schliessen-Knopf: in den Tray statt beenden (falls eingeschaltet)
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.app_handle().state::<desktop::Desktop>().hide_on_close() {
                    api.prevent_close();
                    let _ = window.hide();
                } else if checks::repair::should_warn_on_close() {
                    // DISM/SFC läuft: nicht einfach schliessen, sondern fragen (Frontend-Sheet)
                    api.prevent_close();
                    let _ = tauri::Emitter::emit(window.app_handle(), "repair-close-warning", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_adapters,
            dns_query,
            port_test,
            get_arp_table,
            get_route_table,
            get_wifi,
            runner::run_command,
            runner::run_action,
            runner::cancel_command,
            system::get_hostname,
            system::is_admin,
            system::restart_as_admin,
            system::get_start_view,
            icmp_ping,
            resolve_name,
            load_config,
            save_config,
            wol_send,
            monitor::monitor_set,
            monitor::monitor_start,
            monitor::monitor_stop,
            monitor::monitor_status,
            monitor::monitor_clear_log,
            lan::lan_scan_start,
            lan::lan_scan_cancel,
            wifi_networks,
            wifi_scan,
            wifi_profiles,
            wifi_connect_profile,
            wifi_connect,
            wifi_disconnect,
            wifi_forget,
            traffic::traffic_poll,
            traffic::traffic_reset,
            get_connections,
            reverse_dns,
            ipprofile::ip_profile_preview,
            ipprofile::ip_profile_apply,
            ipprofile::ip_profile_keep,
            ipprofile::ip_profile_revert,
            desktop::set_compact,
            desktop::get_compact,
            update::update_check,
            update::update_download,
            update::update_cancel,
            update::update_open_folder,
            checks::repair::repair_temp_scan,
            checks::repair::repair_temp_run,
            checks::repair::repair_firewall_preview,
            checks::repair::repair_firewall_run,
            checks::repair::repair_sysfiles_run,
            checks::repair::repair_sysfiles_cancel,
            checks::repair::repair_quit,
            uninstall::uninstall_preview,
            uninstall::uninstall_run,
            uninstall::uninstall_finish,
            uninstall::uninstall_open_folder,
            desktop::autostart_get,
            desktop::autostart_set,
            desktop::open_release_page,
            desktop::open_data_folder,
            pawnio::pawnio_status,
            pawnio::pawnio_install,
            pawnio::pawnio_uninstall,
            pawnio::pawnio_cancel,
            pawnio::pawnio_open_info,
            paths::get_data_location,
            winver::get_windows_version,
            sysinfo::info_system,
            hwinfo::info_hardware,
            storage::info_storage,
            storage::info_disk_health,
            links::links_list,
            links::link_open,
            battery::info_battery,
            battery::info_battery_present,
            checks::checks_jobs,
            checks::checks_run,
            checks::open::checks_open,
            checks::store::checks_load_last,
            checks::store::checks_save_last,
            checks::cooling::cooling_status,
            checks::cooling::cooling_start,
            checks::cooling::cooling_poll,
            checks::cooling::cooling_stop,
            software::info_software,
            report::report_save,
            report::report_open,
            temps::temps_read,
            temps::temps_release,
            smart::smart_details,
            perf::perf_state,
            perf::perf_plan,
            perf::perf_apply,
            perf::perf_cancel,
            setup::setup_state,
            setup::setup_plan,
            setup::setup_apply,
            setup::setup_cancel,
            setup::setup_updates_search,
            setup::setup_updates_cancel,
            setup::setup_preset_load,
            setup::setup_preset_import,
            setup::setup_preset_save,
        ])
        .build(tauri::generate_context!())
        .expect("Sys-Conf konnte nicht gestartet werden");

    app.run(|app_handle, event| {
        // Beim Beenden alle Kindprozesse und Hintergrund-Threads stoppen.
        if let RunEvent::Exit = event {
            // Offene IP-Änderung ohne „Behalten“ zuerst zurücknehmen (wartet darauf)
            app_handle.state::<ipprofile::IpGuard>().revert_and_wait();
            app_handle.state::<runner::Runner>().kill_all();
            app_handle.state::<monitor::Monitor>().stop();
            app_handle.state::<lan::LanScanner>().cancel_all();
            // Kühlungs-Check: Last sofort beenden
            checks::cooling::stop_with(checks::cooling::End::Closing);
            // Leistung: laufendes Anwenden zwischen zwei Einstellungen anhalten (Snapshot liegt schon)
            perf::exec::cancel();
            // Sys-Conf entfernen: WebView2-Daten (erst jetzt frei) löschen, dann Deinstaller starten
            uninstall::on_exit();
        }
    });
}
