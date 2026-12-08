//! PawnIO – optionale Komponente für die CPU-Temperatur (Etappe 2, Stufe B).
//!
//! PawnIO ist ein signierter Kernel-Treiber von namazso (<https://pawnio.eu>), der kleine,
//! ebenfalls signierte Module ausführt. Sys-Conf nutzt ihn nur, um feste CPU-Register zu
//! LESEN (siehe `cpu_temp.rs`).
//!
//! Verbindliche Regeln (auch in CLAUDE.md):
//! 1. Nichts wird je ohne ausdrücklichen Klick heruntergeladen oder installiert.
//! 2. Sys-Conf bündelt keinen Treiber und keinen Installer in der exe und lädt den Treiber
//!    nicht selbst in den Kernel. Es lädt den offiziellen Installer herunter und startet ihn.
//! 3. Nie die Variante `-unrestricted` (testsigniert) – es gibt dafür keinen Code-Pfad.
//! 4. Gelesen wird über eine feste Whitelist von Registern (cpu_temp.rs); keine allgemeine
//!    Lesefunktion fürs Frontend, nie eine Schreiboperation.
//! 5. Der Dialog sagt: „Auf Firmen-PCs vorher mit der IT abklären“.
//!
//! Ablauf der Installation:
//! * Download über WinHTTP (Teil von Windows, kein HTTP-Crate): nur https, nur Hosts aus
//!   `ALLOWED_HOSTS`, Weiterleitungen selbst geprüft (nie automatisch), höchstens 20 MB,
//!   Zeitlimits, Fortschritt, Abbrechen.
//! * Prüfung VOR dem Start: SHA-256 muss dem festen Wert entsprechen UND die Authenticode-
//!   Signatur muss gültig sein mit Herausgeber `namazso.eu`. Sonst wird nichts gestartet
//!   und die Datei gelöscht.
//! * Start: `PawnIO_setup.exe -install -silent` mit „Als Administrator“ (UAC), Warten,
//!   Exit-Code auswerten (0 ok, 3010/1641 Neustart nötig, UAC abgelehnt = „Abgebrochen“).
//! * Offline: `PawnIO_setup.exe` neben sys-conf.exe – gleiche Prüfung; nur genau die
//!   geprüfte Version (gleicher Hash), andere Versionen werden abgelehnt.

use serde::Serialize;

/// Geprüfte Version des offiziellen Installers.
pub const PAWNIO_VERSION: &str = "2.2.0";
/// Offizielle Download-Adresse (GitHub-Release von namazso/PawnIO.Setup, wie im winget-Manifest).
pub const PAWNIO_URL: &str = "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe";
/// SHA-256 von PawnIO_setup.exe 2.2.0 (winget-Manifest namazso.PawnIO 2.2.0; selbst nachgerechnet).
pub const PAWNIO_SHA256: &str = "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";
/// Erwarteter Herausgeber (CN des Signaturzertifikats).
pub const PAWNIO_SIGNER_CN: &str = "namazso.eu";
/// Dateiname des Installers (auch für die Offline-Variante neben sys-conf.exe).
pub const INSTALLER_NAME: &str = "PawnIO_setup.exe";
/// Argumente für die Installation (laut winget-Manifest).
pub const INSTALL_ARGS: &str = "-install -silent";
/// Offizielle Seite für „Mehr erfahren“.
pub const INFO_URL: &str = "https://pawnio.eu/";
/// Obergrenze für den Download (der Installer hat ca. 3.4 MB).
pub const MAX_DOWNLOAD_BYTES: u64 = 20 * 1024 * 1024;
/// Zeitlimits (ms) für Namensauflösung/Verbindung bzw. Senden/Empfangen.
pub const CONNECT_TIMEOUT_MS: i32 = 15_000;
pub const TRANSFER_TIMEOUT_MS: i32 = 30_000;
/// Höchstens so viele Weiterleitungen (GitHub braucht eine).
pub const MAX_REDIRECTS: usize = 5;
/// Erlaubte Hosts: GitHub und die Server, auf die GitHub Release-Dateien weiterleitet.
pub const ALLOWED_HOSTS: &[&str] = &["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
/// Höchstens so lange auf den Installer warten.
pub const INSTALL_TIMEOUT_MS: u32 = 10 * 60 * 1000;

// ---------------------------------------------------------------------------
// Reine Logik (getestet)
// ---------------------------------------------------------------------------

/// Eine geprüfte https-Adresse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpsUrl {
    pub host: String,
    /// Pfad inkl. Query, beginnt mit „/“
    pub path: String,
}

/// Nur `https://<erlaubter Host>[:443]/…` – kein http, keine Anmeldedaten, kein anderer Port.
pub fn parse_https(url: &str) -> Result<HttpsUrl, String> {
    let url = url.trim();
    if url.len() > 4096 || url.chars().any(|c| c.is_control() || c == ' ' || c == '\\') {
        return Err("Ungültige Adresse.".into());
    }
    let rest = url
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &url[8..])
        .ok_or("Nur https-Adressen sind erlaubt.")?;
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.contains('@') {
        return Err("Adressen mit Anmeldedaten sind nicht erlaubt.".into());
    }
    let host = match authority.rsplit_once(':') {
        Some((h, "443")) => h,
        Some(_) => return Err("Nur der Standard-Port 443 ist erlaubt.".into()),
        None => authority,
    }
    .to_ascii_lowercase();
    if !ALLOWED_HOSTS.contains(&host.as_str()) {
        return Err(format!("Der Server „{host}“ ist nicht erlaubt."));
    }
    // Fragment (#…) wird nie gesendet
    let path = path.split('#').next().unwrap_or("/");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Ok(HttpsUrl { host, path })
}

/// Ziel einer Weiterleitung (Location-Header) prüfen. Relative Angaben („/pfad“) gelten
/// für denselben Host; alles andere muss wieder eine erlaubte https-Adresse sein.
pub fn redirect_target(current: &HttpsUrl, location: &str) -> Result<HttpsUrl, String> {
    let loc = location.trim();
    if loc.starts_with('/') && !loc.starts_with("//") {
        return parse_https(&format!("https://{}{}", current.host, loc));
    }
    parse_https(loc).map_err(|e| format!("Weiterleitung abgelehnt: {e}"))
}

/// Ergebnis von Installation/Deinstallation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Done,
    RebootRequired,
    Cancelled,
    Failed,
}

/// ERROR_SUCCESS_REBOOT_REQUIRED / ERROR_SUCCESS_REBOOT_INITIATED
pub const EXIT_REBOOT_REQUIRED: u32 = 3010;
pub const EXIT_REBOOT_INITIATED: u32 = 1641;
/// ERROR_CANCELLED (UAC-Abfrage abgelehnt)
pub const ERROR_CANCELLED: u32 = 1223;

/// Exit-Code des Installers → Ergebnis. (Der Installer meldet DOS-Fehlercodes.)
pub fn outcome_from_exit(code: u32) -> Outcome {
    match code {
        0 => Outcome::Done,
        EXIT_REBOOT_REQUIRED | EXIT_REBOOT_INITIATED => Outcome::RebootRequired,
        ERROR_CANCELLED => Outcome::Cancelled,
        _ => Outcome::Failed,
    }
}

/// Text zum Ergebnis.
pub fn outcome_message(o: Outcome, code: u32, uninstall: bool) -> String {
    let what = if uninstall { "Deinstallation" } else { "Installation" };
    match o {
        Outcome::Done if uninstall => "PawnIO wurde entfernt.".into(),
        Outcome::Done => "PawnIO ist installiert.".into(),
        Outcome::RebootRequired => format!("{what} fertig – Windows braucht einen Neustart, damit sie wirksam wird."),
        Outcome::Cancelled => "Abgebrochen.".into(),
        Outcome::Failed => format!("Die {what} ist gescheitert (Fehlercode {code})."),
    }
}

/// Ergebnis der Geräteprüfung (`\\?\GLOBALROOT\Device\PawnIO` öffnen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceProbe {
    Ready,
    /// Zugriff verweigert – PawnIO erlaubt nur Administratoren (Geräte-ACL SY + BA)
    AccessDenied,
    /// Gerät nicht vorhanden – Treiber nicht installiert oder nicht geladen
    Missing,
    Other(u32),
}

/// Zustand für Oberfläche und Bericht.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PawnioStatus {
    /// "missing" | "ready" | "admin" | "reboot" | "error" | "busy"
    pub state: &'static str,
    /// installierte Version (Registry), falls bekannt
    pub version: Option<String>,
    pub installed_by_sysconf: bool,
    /// konkrete Meldung (Fehler, Hinweis)
    pub message: Option<String>,
    /// PawnIO_setup.exe liegt neben sys-conf.exe
    pub local_installer: bool,
    /// Version, die Sys-Conf installieren würde
    pub pinned_version: &'static str,
    /// Deinstallation möglich (Registry-Eintrag vorhanden)
    pub uninstall_available: bool,
}

/// Eingaben für `derive_status` (alles, was Windows liefert).
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub registry_version: Option<String>,
    pub device: Option<DeviceProbe>,
    pub reboot_pending: bool,
    pub busy: bool,
    pub installed_by_sysconf: bool,
    pub local_installer: bool,
    pub uninstall_available: bool,
}

/// Reine Ableitung des Zustands.
pub fn derive_status(f: &Facts) -> PawnioStatus {
    let device = f.device.unwrap_or(DeviceProbe::Missing);
    let installed = f.registry_version.is_some() || matches!(device, DeviceProbe::Ready | DeviceProbe::AccessDenied);
    let (state, message): (&'static str, Option<String>) = if f.busy {
        ("busy", None)
    } else if f.reboot_pending && device != DeviceProbe::Ready {
        ("reboot", Some("Windows braucht einen Neustart, bevor PawnIO genutzt werden kann.".into()))
    } else if !installed {
        ("missing", None)
    } else {
        match device {
            DeviceProbe::Ready => ("ready", None),
            DeviceProbe::AccessDenied => ("admin", Some("PawnIO ist installiert. Zum Auslesen braucht Sys-Conf Administratorrechte.".into())),
            DeviceProbe::Missing => (
                "error",
                Some(
                    "PawnIO ist installiert, aber der Treiber läuft nicht. Oft hilft ein Neustart; sonst blockiert ihn eventuell \
                     die Speicher-Integrität (Kernisolierung) oder ein Virenschutz."
                        .into(),
                ),
            ),
            DeviceProbe::Other(code) => ("error", Some(format!("PawnIO ist installiert, lässt sich aber nicht öffnen (Fehler {code})."))),
        }
    };
    PawnioStatus {
        state,
        version: f.registry_version.clone(),
        installed_by_sysconf: f.installed_by_sysconf,
        message,
        local_installer: f.local_installer,
        pinned_version: PAWNIO_VERSION,
        uninstall_available: f.uninstall_available,
    }
}

/// Befehlszeile aus der Registry (UninstallString) zerlegen: `"C:\x\a.exe" -arg` oder `C:\x\a.exe -arg`.
/// Nur absolute Pfade auf eine .exe; sonst None (dann wird nichts gestartet).
pub fn split_command(cmd: &str) -> Option<(String, String)> {
    let cmd = cmd.trim();
    let (exe, args) = if let Some(rest) = cmd.strip_prefix('"') {
        let end = rest.find('"')?;
        (&rest[..end], rest[end + 1..].trim())
    } else {
        let lower = cmd.to_ascii_lowercase();
        let end = lower.find(".exe")? + 4;
        (&cmd[..end], cmd[end..].trim())
    };
    let bytes = exe.as_bytes();
    let absolute = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
    if !absolute || !exe.to_ascii_lowercase().ends_with(".exe") || exe.contains("..") || exe.contains('"') {
        return None;
    }
    Some((exe.to_string(), args.to_string()))
}

// ---------------------------------------------------------------------------
// Fortschritt, Abbrechen, „läuft gerade“
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, Ordering};

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
/// In dieser Sitzung installiert, Windows will neu starten
static REBOOT_PENDING: AtomicBool = AtomicBool::new(false);

/// Fortschritt an die Oberfläche (Event „pawnio-progress“).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// "download" | "verify" | "install" | "uninstall"
    pub phase: &'static str,
    pub done: u64,
    pub total: Option<u64>,
}

/// Ergebnis für die Oberfläche.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub outcome: Outcome,
    pub message: String,
}

/// Nur eine Aktion gleichzeitig; gibt BUSY beim Verlassen wieder frei.
struct BusyGuard;
impl BusyGuard {
    fn take() -> Result<BusyGuard, String> {
        if BUSY.swap(true, Ordering::SeqCst) {
            return Err("Es läuft bereits eine PawnIO-Aktion.".into());
        }
        CANCEL.store(false, Ordering::SeqCst);
        Ok(BusyGuard)
    }
}
impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Meldung, wenn Hash oder Signatur nicht stimmen (Vorgabe).
pub const MISMATCH: &str = "Die Datei stimmt nicht mit der erwarteten überein";

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::winreg::{read_string, Root};
    use crate::winutil::{from_wide, wide, OwnedHandle};
    use std::ffi::c_void;
    use std::io::{Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, WAIT_OBJECT_0};
    use windows_sys::Win32::Networking::WinHttp::*;
    use windows_sys::Win32::Security::Cryptography::{CertGetNameStringW, CERT_NAME_ATTR_TYPE, szOID_COMMON_NAME};
    use windows_sys::Win32::Security::WinTrust::{
        WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
        WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    };
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO";
    /// Pfad des PawnIO-Geräts (`\Device\PawnIO` aus pawnio_um.h, über GLOBALROOT erreichbar)
    const DEVICE_PATH: &str = r"\\?\GLOBALROOT\Device\PawnIO";

    // ---- Gerät -------------------------------------------------------------------------

    /// Gerät öffnen (wie PawnIOLib: Lesen + Schreiben). Fehler = Windows-Fehlercode.
    pub fn open_device() -> Result<OwnedHandle, u32> {
        let path = wide(DEVICE_PATH);
        // SAFETY: nullterminierter Pfad; Handle schliesst OwnedHandle.
        let h = unsafe {
            CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
        };
        // SAFETY: GetLastError direkt nach dem Aufruf.
        OwnedHandle::new(h).ok_or_else(|| unsafe { GetLastError() })
    }

    fn probe_device() -> DeviceProbe {
        match open_device() {
            Ok(_) => DeviceProbe::Ready,
            Err(ERROR_ACCESS_DENIED) => DeviceProbe::AccessDenied,
            Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => DeviceProbe::Missing,
            Err(code) => DeviceProbe::Other(code),
        }
    }

    fn reg(value: &str) -> Option<String> {
        read_string(Root::LocalMachine, UNINSTALL_KEY, value).ok().flatten().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    /// Installierte PawnIO-Version laut Registry (Uninstall\PawnIO, DisplayVersion).
    pub fn installed_version() -> Option<String> {
        reg("DisplayVersion")
    }

    pub fn local_installer() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let p = exe.parent()?.join(INSTALLER_NAME);
        p.is_file().then_some(p)
    }

    pub fn status() -> PawnioStatus {
        derive_status(&Facts {
            registry_version: installed_version(),
            device: Some(probe_device()),
            reboot_pending: REBOOT_PENDING.load(Ordering::SeqCst),
            busy: BUSY.load(Ordering::SeqCst),
            installed_by_sysconf: crate::config::load().config.pawnio_installed_by_sysconf,
            local_installer: local_installer().is_some(),
            uninstall_available: reg("QuietUninstallString").or_else(|| reg("UninstallString")).is_some(),
        })
    }

    // ---- Download (WinHTTP) ---------------------------------------------------------------

    /// WinHTTP-Handle, schliesst sich selbst.
    struct HInternet(*mut c_void);
    impl HInternet {
        fn new(h: *mut c_void, what: &str) -> Result<HInternet, String> {
            if h.is_null() {
                // SAFETY: GetLastError direkt nach dem Aufruf.
                Err(format!("{what} gescheitert (Fehler {}).", unsafe { GetLastError() }))
            } else {
                Ok(HInternet(h))
            }
        }
    }
    impl Drop for HInternet {
        fn drop(&mut self) {
            // SAFETY: Handle stammt von WinHTTP und wird genau einmal geschlossen.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn net_error(code: u32) -> String {
        match code {
            12002 => "Zeitüberschreitung beim Herunterladen.".into(),
            12007 => "Der Server wurde nicht gefunden (keine Internetverbindung?).".into(),
            12029 | 12030 => "Keine Verbindung zum Server.".into(),
            12175 | 12045 | 12044 | 12057 => "Die sichere Verbindung (TLS) konnte nicht aufgebaut werden.".into(),
            _ => format!("Herunterladen gescheitert (Fehler {code})."),
        }
    }

    fn last_error() -> u32 {
        // SAFETY: liest nur den Fehlercode des Threads.
        unsafe { GetLastError() }
    }

    fn header_u32(req: &HInternet, info: u32) -> Option<u32> {
        let mut v = 0u32;
        let mut len = 4u32;
        // SAFETY: v hat 4 Byte; Rückgabe als Zahl (FLAG_NUMBER).
        let ok = unsafe { WinHttpQueryHeaders(req.0, info | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), &mut v as *mut u32 as *mut c_void, &mut len, std::ptr::null_mut()) };
        (ok != 0).then_some(v)
    }

    fn header_string(req: &HInternet, info: u32) -> Option<String> {
        let mut buf = vec![0u16; 2048];
        let mut len = (buf.len() * 2) as u32;
        // SAFETY: Puffergrösse in Bytes; WinHTTP schreibt höchstens so viel.
        let ok = unsafe { WinHttpQueryHeaders(req.0, info, std::ptr::null(), buf.as_mut_ptr() as *mut c_void, &mut len, std::ptr::null_mut()) };
        (ok != 0).then(|| from_wide(&buf[..(len as usize / 2).min(buf.len())]))
    }

    /// Lädt die Datei in den Speicher (höchstens MAX_DOWNLOAD_BYTES).
    pub fn download(url: &str, progress: &dyn Fn(u64, Option<u64>)) -> Result<Vec<u8>, String> {
        let mut target = parse_https(url)?;
        let agent = wide(&format!("Sys-Conf/{}", env!("CARGO_PKG_VERSION")));
        // SAFETY: Agent-String nullterminiert; Proxy automatisch wie im System eingestellt.
        let session = HInternet::new(
            unsafe { WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0) },
            "WinHTTP",
        )?;
        // SAFETY: gültiger Session-Handle.
        unsafe {
            WinHttpSetTimeouts(session.0, CONNECT_TIMEOUT_MS, CONNECT_TIMEOUT_MS, TRANSFER_TIMEOUT_MS, TRANSFER_TIMEOUT_MS);
            // Nur TLS 1.2/1.3 (1.3 fehlt auf alten Windows-10-Builds → dann nur 1.2)
            let both = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
            if WinHttpSetOption(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, &both as *const u32 as *const c_void, 4) == 0 {
                let only12 = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
                WinHttpSetOption(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, &only12 as *const u32 as *const c_void, 4);
            }
        }
        for _ in 0..=MAX_REDIRECTS {
            if CANCEL.load(Ordering::SeqCst) {
                return Err("Abgebrochen.".into());
            }
            let host = wide(&target.host);
            // SAFETY: Session gültig, Host nullterminiert.
            let connect = HInternet::new(unsafe { WinHttpConnect(session.0, host.as_ptr(), 443, 0) }, "Verbindung")?;
            let verb = wide("GET");
            let path = wide(&target.path);
            // SAFETY: Strings nullterminiert; nur https (WINHTTP_FLAG_SECURE).
            let req = HInternet::new(
                unsafe { WinHttpOpenRequest(connect.0, verb.as_ptr(), path.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), WINHTTP_FLAG_SECURE) },
                "Anfrage",
            )?;
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            // SAFETY: Weiterleitungen nie automatisch – jede wird unten selbst geprüft.
            unsafe { WinHttpSetOption(req.0, WINHTTP_OPTION_REDIRECT_POLICY, &never as *const u32 as *const c_void, 4) };
            // SAFETY: Anfrage ohne Körper.
            if unsafe { WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) } == 0 || unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) } == 0 {
                return Err(net_error(last_error()));
            }
            let status = header_u32(&req, WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let loc = header_string(&req, WINHTTP_QUERY_LOCATION).ok_or("Weiterleitung ohne Ziel.")?;
                target = redirect_target(&target, &loc)?;
                continue;
            }
            if status != 200 {
                return Err(format!("Der Server antwortet mit Status {status}."));
            }
            let total = header_u32(&req, WINHTTP_QUERY_CONTENT_LENGTH).map(u64::from);
            if total.is_some_and(|t| t > MAX_DOWNLOAD_BYTES) {
                return Err("Die Datei ist grösser als erwartet – abgebrochen.".into());
            }
            let mut data: Vec<u8> = Vec::with_capacity(total.unwrap_or(4 << 20) as usize);
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                if CANCEL.load(Ordering::SeqCst) {
                    return Err("Abgebrochen.".into());
                }
                let mut got = 0u32;
                // SAFETY: Puffer mit angegebener Länge.
                if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut got) } == 0 {
                    return Err(net_error(last_error()));
                }
                if got == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..got as usize]);
                if data.len() as u64 > MAX_DOWNLOAD_BYTES {
                    return Err("Die Datei ist grösser als erwartet – abgebrochen.".into());
                }
                progress(data.len() as u64, total);
            }
            return Ok(data);
        }
        Err("Zu viele Weiterleitungen.".into())
    }

    // ---- Prüfen ---------------------------------------------------------------------------

    /// Authenticode prüfen (Datei über den offenen Handle) und CN des Signierers liefern.
    /// Ohne Sperrlisten-Abfrage im Netz (der feste Hash ist die erste Prüfung).
    pub fn signer_cn(path: &Path, file: &std::fs::File) -> Result<String, String> {
        let wpath = wide(&path.to_string_lossy());
        let mut info = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: wpath.as_ptr(),
            hFile: file.as_raw_handle() as _,
            pgKnownSubject: std::ptr::null_mut(),
        };
        let mut data = WINTRUST_DATA {
            cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        data.Anonymous.pFile = &mut info;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // SAFETY: Strukturen korrekt gefüllt, leben bis nach dem CLOSE-Aufruf unten.
        let r = unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, &mut data as *mut WINTRUST_DATA as *mut c_void) };
        let cn = if r == 0 {
            // SAFETY: Zustandsdaten von VERIFY; Zeiger nur bis CLOSE gültig, darum hier kopieren.
            unsafe {
                let prov = WTHelperProvDataFromStateData(data.hWVTStateData);
                let sgnr = if prov.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(prov, 0, 0, 0) };
                if sgnr.is_null() || (*sgnr).csCertChain == 0 || (*sgnr).pasCertChain.is_null() {
                    None
                } else {
                    let cert = (*(*sgnr).pasCertChain).pCert;
                    let mut buf = [0u16; 256];
                    let n = CertGetNameStringW(cert, CERT_NAME_ATTR_TYPE, 0, szOID_COMMON_NAME as *const c_void, buf.as_mut_ptr(), buf.len() as u32);
                    (n > 1).then(|| from_wide(&buf))
                }
            }
        } else {
            None
        };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        // SAFETY: gibt die Zustandsdaten wieder frei.
        unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, &mut data as *mut WINTRUST_DATA as *mut c_void) };
        if r != 0 {
            return Err(format!("Signatur ungültig (0x{:08X}).", r as u32));
        }
        cn.ok_or_else(|| "Signierer nicht lesbar.".into())
    }

    /// Datei gesperrt öffnen (andere dürfen nur noch lesen) und vollständig prüfen:
    /// Hash (optional) + Signatur + Herausgeber. Die Sperre bleibt, solange der Rückgabewert lebt –
    /// so kann die Datei zwischen Prüfung und Start nicht ausgetauscht werden.
    pub fn verify_locked(path: &Path, expected_sha256: Option<&str>) -> Result<std::fs::File, String> {
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ) // kein Schreiben/Löschen durch andere
            .open(path)
            .map_err(|e| format!("Datei nicht lesbar: {e}"))?;
        if let Some(hash) = expected_sha256 {
            let mut bytes = Vec::new();
            Read::by_ref(&mut f).take(MAX_DOWNLOAD_BYTES + 1).read_to_end(&mut bytes).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
            if bytes.len() as u64 > MAX_DOWNLOAD_BYTES || !crate::sha256::matches(&bytes, hash) {
                return Err(MISMATCH.into());
            }
        }
        match signer_cn(path, &f) {
            Ok(cn) if cn == PAWNIO_SIGNER_CN => Ok(f),
            Ok(cn) => Err(format!("{MISMATCH} (Herausgeber „{cn}“ statt „{PAWNIO_SIGNER_CN}“).")),
            Err(e) => Err(format!("{MISMATCH} ({e})")),
        }
    }

    // ---- Starten --------------------------------------------------------------------------

    /// COM für ShellExecuteEx in diesem (Hintergrund-)Thread.
    struct Com(bool);
    impl Com {
        fn init() -> Com {
            // SAFETY: Initialisierung für diesen Thread; S_OK/S_FALSE müssen wieder freigegeben werden.
            Com(unsafe { CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) } >= 0)
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: passend zu CoInitializeEx oben.
                unsafe { CoUninitialize() };
            }
        }
    }

    /// Mit „Als Administrator“ starten und warten. Ok(Exit-Code) bzw. Err(ERROR_CANCELLED) bei abgelehnter UAC.
    fn run_elevated(exe: &Path, args: &str) -> Result<u32, u32> {
        let _com = Com::init();
        let verb = wide("runas");
        let file = wide(&exe.to_string_lossy());
        let params = wide(args);
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: verb.as_ptr(),
            lpFile: file.as_ptr(),
            lpParameters: params.as_ptr(),
            nShow: SW_SHOWNORMAL,
            ..Default::default()
        };
        // SAFETY: Strings leben bis nach dem Aufruf; hProcess wird unten geschlossen.
        if unsafe { ShellExecuteExW(&mut sei) } == 0 {
            return Err(last_error());
        }
        if sei.hProcess.is_null() {
            return Err(0);
        }
        // SAFETY: Prozess-Handle von ShellExecuteEx.
        let waited = unsafe { WaitForSingleObject(sei.hProcess, INSTALL_TIMEOUT_MS) };
        let mut code = 0u32;
        // SAFETY: wie oben; danach schliessen.
        let got = unsafe { GetExitCodeProcess(sei.hProcess, &mut code) };
        unsafe { CloseHandle(sei.hProcess) };
        if waited != WAIT_OBJECT_0 || got == 0 {
            return Err(0x5B4); // ERROR_TIMEOUT
        }
        Ok(code)
    }

    /// Eigener Ordner für den Installer: portabel `Sys-Conf-Daten\cache`, sonst `%TEMP%\Sys-Conf`.
    fn temp_dir() -> Result<PathBuf, String> {
        let base = if crate::paths::location().portable {
            crate::paths::data_dir()?.join("cache")
        } else {
            std::env::temp_dir().join("Sys-Conf")
        };
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = base.join(format!("pawnio-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| format!("Ordner {} lässt sich nicht anlegen: {e}", dir.display()))?;
        Ok(dir)
    }

    /// Räumt den Temp-Ordner auf, egal wie es ausgeht.
    struct TempDir(PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub fn install(local: bool, progress: &dyn Fn(Progress)) -> Result<ActionResult, String> {
        let _busy = BusyGuard::take()?;
        // 1. Datei holen (Download oder lokale Datei neben sys-conf.exe)
        let bytes = if local {
            let p = local_installer().ok_or("Keine PawnIO_setup.exe neben sys-conf.exe gefunden.")?;
            let len = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(u64::MAX);
            if len > MAX_DOWNLOAD_BYTES {
                return Err(MISMATCH.into());
            }
            std::fs::read(&p).map_err(|e| format!("{INSTALLER_NAME} nicht lesbar: {e}"))?
        } else {
            download(PAWNIO_URL, &|done, total| progress(Progress { phase: "download", done, total }))?
        };
        // 2. Hash schon im Speicher prüfen – stimmt er nicht, wird gar nichts geschrieben
        progress(Progress { phase: "verify", done: 0, total: None });
        if !crate::sha256::matches(&bytes, PAWNIO_SHA256) {
            return Err(if local {
                format!("{MISMATCH}: Die lokale {INSTALLER_NAME} ist nicht die geprüfte Version {PAWNIO_VERSION}.")
            } else {
                format!("{MISMATCH}.")
            });
        }
        // 3. In den eigenen Temp-Ordner schreiben, gesperrt erneut prüfen (Hash + Signatur)
        let dir = TempDir(temp_dir()?);
        let path = dir.0.join(INSTALLER_NAME);
        {
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| format!("Datei kann nicht geschrieben werden: {e}"))?;
            f.write_all(&bytes).and_then(|_| f.sync_all()).map_err(|e| format!("Datei kann nicht geschrieben werden: {e}"))?;
        }
        let lock = verify_locked(&path, Some(PAWNIO_SHA256))?;
        if CANCEL.load(Ordering::SeqCst) {
            return Ok(ActionResult { outcome: Outcome::Cancelled, message: "Abgebrochen.".into() });
        }
        // 4. Starten (UAC) und warten – die Sperre hält, bis der Installer fertig ist
        progress(Progress { phase: "install", done: 0, total: None });
        let result = run_elevated(&path, INSTALL_ARGS);
        drop(lock);
        let (outcome, code) = match result {
            Ok(code) => (outcome_from_exit(code), code),
            Err(ERROR_CANCELLED) => (Outcome::Cancelled, ERROR_CANCELLED),
            Err(code) => (Outcome::Failed, code),
        };
        if matches!(outcome, Outcome::Done | Outcome::RebootRequired) {
            let _ = crate::config::set_pawnio_flag(true);
        }
        if outcome == Outcome::RebootRequired {
            REBOOT_PENDING.store(true, Ordering::SeqCst);
        }
        Ok(ActionResult { outcome, message: outcome_message(outcome, code, false) })
        // TempDir räumt beim Verlassen auf
    }

    pub fn uninstall(progress: &dyn Fn(Progress)) -> Result<ActionResult, String> {
        let _busy = BusyGuard::take()?;
        let cmd = reg("QuietUninstallString").or_else(|| reg("UninstallString")).ok_or("PawnIO ist nicht (mehr) als installiertes Programm eingetragen.")?;
        let (exe, args) = split_command(&cmd).ok_or("Der Deinstallations-Eintrag ist ungewöhnlich – Sys-Conf startet ihn nicht. Bitte über Windows → Apps deinstallieren.")?;
        let exe = PathBuf::from(exe);
        // Deinstaller: Signatur + Herausgeber prüfen (Hash nicht – die installierte Version kann abweichen)
        let lock = verify_locked(&exe, None).map_err(|e| format!("{e} – Sys-Conf startet den Deinstaller nicht. Bitte über Windows → Apps deinstallieren."))?;
        progress(Progress { phase: "uninstall", done: 0, total: None });
        let result = run_elevated(&exe, &args);
        drop(lock);
        let (outcome, code) = match result {
            Ok(code) => (outcome_from_exit(code), code),
            Err(ERROR_CANCELLED) => (Outcome::Cancelled, ERROR_CANCELLED),
            Err(code) => (Outcome::Failed, code),
        };
        if matches!(outcome, Outcome::Done | Outcome::RebootRequired) {
            let _ = crate::config::set_pawnio_flag(false);
            REBOOT_PENDING.store(false, Ordering::SeqCst);
        }
        Ok(ActionResult { outcome, message: outcome_message(outcome, code, true) })
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn status() -> PawnioStatus {
        derive_status(&Facts::default())
    }
    pub fn install(_local: bool, _p: &dyn Fn(Progress)) -> Result<ActionResult, String> {
        let _busy = BusyGuard::take()?;
        Err("Nur unter Windows verfügbar.".into())
    }
    pub fn uninstall(_p: &dyn Fn(Progress)) -> Result<ActionResult, String> {
        Err("Nur unter Windows verfügbar.".into())
    }
}

#[cfg(windows)]
pub use imp::{installed_version, open_device};

// ---------------------------------------------------------------------------
// Tauri-Commands (das Frontend schickt nur „lokal ja/nein“ – keine Pfade, keine URLs)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn pawnio_status() -> Result<PawnioStatus, String> {
    crate::blocking(|| Ok(imp::status())).await
}

#[tauri::command]
pub async fn pawnio_install(app: tauri::AppHandle, local: bool) -> Result<ActionResult, String> {
    use tauri::Emitter;
    let result = crate::blocking(move || imp::install(local, &|p| drop(app.emit("pawnio-progress", p)))).await;
    // Neue Treibersitzung beim nächsten Messen (alter Zustand „kein Gerät“ verwerfen)
    crate::temps::release();
    result
}

#[tauri::command]
pub async fn pawnio_uninstall(app: tauri::AppHandle) -> Result<ActionResult, String> {
    use tauri::Emitter;
    // Offene Handles aufs Gerät zuerst schliessen, sonst blockiert die Deinstallation
    crate::temps::release();
    crate::blocking(move || imp::uninstall(&|p| drop(app.emit("pawnio-progress", p)))).await
}

/// Download abbrechen (wirkt zwischen zwei Datenblöcken bzw. vor dem Start des Installers).
#[tauri::command]
pub fn pawnio_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Offizielle Seite von PawnIO öffnen (feste Adresse, nichts vom Frontend).
#[tauri::command]
pub fn pawnio_open_info() -> Result<(), String> {
    // Regel 21: nie einen Browser mit Adminrechten (erhöht: über den Explorer)
    crate::links::open_web(INFO_URL).map_err(|e| format!("Der Browser konnte nicht ohne Adminrechte geöffnet werden ({e}). Adresse: {INFO_URL}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feste_werte() {
        assert_eq!(PAWNIO_SHA256.len(), 64);
        assert!(PAWNIO_SHA256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert!(PAWNIO_URL.contains(PAWNIO_VERSION));
        assert!(parse_https(PAWNIO_URL).is_ok(), "eigene Adresse ist erlaubt");
        assert!(!INSTALL_ARGS.contains("unrestricted"), "nie die testsignierte Variante");
        assert!(!PAWNIO_URL.to_lowercase().contains("unrestricted"));
    }

    #[test]
    fn adressen_pruefen() {
        let u = parse_https("https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe").unwrap();
        assert_eq!(u.host, "github.com");
        assert_eq!(u.path, "/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe");
        assert_eq!(parse_https("HTTPS://GitHub.com:443").unwrap(), HttpsUrl { host: "github.com".into(), path: "/".into() });
        assert!(parse_https("http://github.com/x").is_err(), "kein http");
        assert!(parse_https("https://github.com:8443/x").is_err(), "kein anderer Port");
        assert!(parse_https("https://evil.example/x").is_err(), "fremder Host");
        assert!(parse_https("https://github.com.evil.example/x").is_err(), "Host nur exakt");
        assert!(parse_https("https://user:pw@github.com/x").is_err(), "keine Anmeldedaten");
        assert!(parse_https("https://evil.example@github.com/x").is_err(), "kein @-Trick");
        assert!(parse_https("https://github.com/a b").is_err(), "keine Leerzeichen");
        assert!(parse_https("ftp://github.com/").is_err());
        assert_eq!(parse_https("https://github.com/x#frag").unwrap().path, "/x", "Fragment wird nie gesendet");
    }

    #[test]
    fn weiterleitungen_pruefen() {
        let cur = parse_https(PAWNIO_URL).unwrap();
        let ok = redirect_target(&cur, "https://release-assets.githubusercontent.com/github-production-release-asset/123?sp=r&sig=abc").unwrap();
        assert_eq!(ok.host, "release-assets.githubusercontent.com");
        assert!(ok.path.contains("sig=abc"), "Query bleibt erhalten");
        assert!(redirect_target(&cur, "https://objects.githubusercontent.com/x").is_ok());
        assert_eq!(redirect_target(&cur, "/namazso/other").unwrap().host, "github.com", "relativ = gleicher Host");
        assert!(redirect_target(&cur, "https://evil.example/PawnIO_setup.exe").is_err(), "fremde Weiterleitung");
        assert!(redirect_target(&cur, "http://release-assets.githubusercontent.com/x").is_err(), "Weiterleitung auf http");
        assert!(redirect_target(&cur, "//evil.example/x").is_err(), "protokollrelative Adresse");
    }

    #[test]
    fn exit_codes() {
        assert_eq!(outcome_from_exit(0), Outcome::Done);
        assert_eq!(outcome_from_exit(3010), Outcome::RebootRequired);
        assert_eq!(outcome_from_exit(1641), Outcome::RebootRequired);
        assert_eq!(outcome_from_exit(1223), Outcome::Cancelled);
        assert_eq!(outcome_from_exit(1603), Outcome::Failed);
        assert_eq!(outcome_from_exit(5), Outcome::Failed);
        assert_eq!(outcome_message(Outcome::Cancelled, 1223, false), "Abgebrochen.");
        assert!(outcome_message(Outcome::Failed, 1603, false).contains("1603"));
        assert!(outcome_message(Outcome::RebootRequired, 3010, false).contains("Neustart"));
        assert_eq!(outcome_message(Outcome::Done, 0, true), "PawnIO wurde entfernt.");
    }

    #[test]
    fn zustand_ableiten() {
        let s = |f: Facts| derive_status(&f).state;
        assert_eq!(s(Facts::default()), "missing");
        assert_eq!(s(Facts { registry_version: Some("2.2.0".into()), device: Some(DeviceProbe::Ready), ..Default::default() }), "ready");
        assert_eq!(s(Facts { registry_version: Some("2.2.0".into()), device: Some(DeviceProbe::AccessDenied), ..Default::default() }), "admin");
        assert_eq!(s(Facts { registry_version: Some("2.2.0".into()), device: Some(DeviceProbe::Missing), ..Default::default() }), "error");
        assert_eq!(s(Facts { registry_version: Some("2.2.0".into()), device: Some(DeviceProbe::Other(31)), ..Default::default() }), "error");
        assert_eq!(s(Facts { registry_version: Some("2.2.0".into()), device: Some(DeviceProbe::Missing), reboot_pending: true, ..Default::default() }), "reboot");
        assert_eq!(s(Facts { registry_version: Some("2.2.0".into()), device: Some(DeviceProbe::Ready), reboot_pending: true, ..Default::default() }), "ready", "nach Neustart bereit");
        assert_eq!(s(Facts { busy: true, ..Default::default() }), "busy");
        // Gerät da, aber kein Registry-Eintrag (z. B. von einem anderen Programm installiert)
        assert_eq!(s(Facts { device: Some(DeviceProbe::Ready), ..Default::default() }), "ready");
        let msg = derive_status(&Facts { registry_version: Some("2.2.0".into()), device: Some(DeviceProbe::Missing), ..Default::default() }).message.unwrap();
        assert!(msg.contains("Neustart"));
    }

    #[test]
    fn deinstallations_befehl() {
        assert_eq!(
            split_command(r#""C:\Program Files\PawnIO\PawnIO_setup.exe" -uninstall"#),
            Some((r"C:\Program Files\PawnIO\PawnIO_setup.exe".into(), "-uninstall".into()))
        );
        assert_eq!(split_command(r"C:\PawnIO\uninstall.exe /S"), Some((r"C:\PawnIO\uninstall.exe".into(), "/S".into())));
        assert_eq!(split_command(r#""C:\PawnIO\un.exe""#), Some((r"C:\PawnIO\un.exe".into(), String::new())));
        assert_eq!(split_command("uninstall.exe"), None, "nur absolute Pfade");
        assert_eq!(split_command(r"\\server\share\x.exe"), None, "keine Netzwerkpfade");
        assert_eq!(split_command(r"C:\x\..\y.exe"), None, "kein ..");
        assert_eq!(split_command(r"C:\x\script.cmd"), None, "nur .exe");
        assert_eq!(split_command(r#""C:\x\a.exe"#), None, "Anführungszeichen nicht geschlossen");
        assert_eq!(split_command("MsiExec.exe /X{GUID}"), None, "MsiExec ohne Pfad wird nicht gestartet");
    }

    #[test]
    fn nur_eine_aktion_gleichzeitig() {
        let a = BusyGuard::take().unwrap();
        assert!(BusyGuard::take().is_err());
        drop(a);
        assert!(BusyGuard::take().is_ok());
    }
}
