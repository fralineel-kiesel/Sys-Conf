//! Prüfung beim Start: Ist die Microsoft Edge WebView2 Runtime installiert?
//!
//! Ohne Runtime kann Tauri kein Fenster anzeigen und die App würde stumm abstürzen.
//! Unter Windows 11 ist sie immer dabei, unter Windows 10 fehlt sie manchmal
//! (z. B. frisch aufgesetzte oder stark abgespeckte Firmen-Images).
//!
//! Vorgehen nach der Microsoft-Doku „Detect if a WebView2 Runtime is already installed“:
//! In der Registry steht unter
//!   `…\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`
//! der Wert `pv` (Versionsnummer). Installiert = `pv` vorhanden, nicht leer und nicht "0.0.0.0".
//! Geprüft werden:
//!   * HKLM\SOFTWARE\WOW6432Node\… (für alle Benutzer, 64-Bit-Windows)
//!   * HKLM\SOFTWARE\… (für alle Benutzer, falls ohne WOW6432Node registriert)
//!   * HKCU\Software\… (nur für diesen Benutzer installiert)
//!
//! Zusätzlich gilt eine „Fixed Version“-Runtime als vorhanden, wenn die Umgebungsvariable
//! WEBVIEW2_BROWSER_EXECUTABLE_FOLDER auf einen Ordner zeigt (selten, z. B. in Firmen).
//!
//! Fehlt die Runtime: deutsche Windows-Meldung (MessageBox) mit dem Angebot, die
//! offizielle Download-Seite zu öffnen – danach beendet sich die App sauber.
//! Das passiert in `lib.rs::run()`, BEVOR Tauri irgendetwas aufbaut.

// Die reine Logik wird nur unter Windows benutzt (unter Linux nur von den Tests).
#![cfg_attr(not(windows), allow(dead_code))]

/// GUID der WebView2 Runtime (Evergreen) bei EdgeUpdate – aus der Microsoft-Doku.
pub const RUNTIME_GUID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

/// Offizielle Download-Seite von Microsoft.
pub const DOWNLOAD_URL: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Ist dieser `pv`-Wert eine echte Version? (nicht fehlend, nicht leer, nicht 0.0.0.0)
pub fn is_valid_version(pv: Option<&str>) -> bool {
    match pv.map(str::trim) {
        Some(v) => !v.is_empty() && v != "0.0.0.0",
        None => false,
    }
}

/// Reine Entscheidung (getestet): irgendeine gültige Version gefunden oder Fixed-Version gesetzt?
pub fn runtime_installed(versions: &[Option<String>], fixed_folder_exists: bool) -> bool {
    fixed_folder_exists || versions.iter().any(|v| is_valid_version(v.as_deref()))
}

/// Text der Meldung (Schweizer Rechtschreibung).
pub const MISSING_TITLE: &str = "Sys-Conf – WebView2 fehlt";
pub const MISSING_TEXT: &str = "Sys-Conf braucht die „Microsoft Edge WebView2 Runtime“, um seine Oberfläche anzuzeigen. \
Auf diesem PC ist sie nicht installiert.\n\n\
Unter Windows 11 ist sie normalerweise schon dabei, unter Windows 10 muss sie manchmal nachinstalliert werden \
(kostenlos, direkt von Microsoft – der „Evergreen Bootstrapper“ reicht).\n\n\
Soll die offizielle Download-Seite von Microsoft jetzt im Browser geöffnet werden?\n\n\
Sys-Conf wird anschliessend beendet. Nach der Installation einfach neu starten.";

#[cfg(windows)]
fn read_versions() -> Vec<Option<String>> {
    use crate::winreg::{read_string, Root};
    let machine_wow = format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{RUNTIME_GUID}");
    let machine = format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{RUNTIME_GUID}");
    let user = format!(r"Software\Microsoft\EdgeUpdate\Clients\{RUNTIME_GUID}");
    // Fehlender Schlüssel = Fehler beim Öffnen → wie „nicht vorhanden“ behandeln
    [
        (Root::LocalMachine, machine_wow),
        (Root::LocalMachine, machine),
        (Root::CurrentUser, user),
    ]
    .into_iter()
    .map(|(root, path)| read_string(root, &path, "pv").ok().flatten())
    .collect()
}

/// Beim Start aufrufen (main.rs). Fehlt die Runtime, kommt die Meldung und der
/// Prozess endet hier mit Code 1 – Tauri wird gar nicht erst gestartet.
#[cfg(windows)]
pub fn ensure_runtime_or_exit() {
    let fixed = std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER")
        .map(|p| std::path::Path::new(&p).is_dir())
        .unwrap_or(false);
    if runtime_installed(&read_versions(), fixed) {
        return;
    }
    if ask_open_download() {
        open_download_page();
    }
    std::process::exit(1);
}

#[cfg(not(windows))]
pub fn ensure_runtime_or_exit() {}

/// MessageBox mit Ja/Nein. true = Ja (Download-Seite öffnen).
#[cfg(windows)]
fn ask_open_download() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONERROR, MB_SETFOREGROUND, MB_YESNO};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let text = wide(MISSING_TEXT);
    let title = wide(MISSING_TITLE);
    // SAFETY: Beide Strings sind nullterminiert und leben bis nach dem Aufruf; kein Elternfenster.
    let r = unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONERROR | MB_SETFOREGROUND) };
    r == IDYES
}

/// Download-Seite im Standardbrowser öffnen (feste Adresse, nichts vom Benutzer).
#[cfg(windows)]
fn open_download_page() {
    use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let verb = wide("open");
    let url = wide(DOWNLOAD_URL);
    // SAFETY: ShellExecute verlangt laut Doku initialisiertes COM; hier läuft noch nichts
    // anderes (Tauri ist noch nicht gestartet). Die Strings leben bis nach dem Aufruf.
    unsafe {
        CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), url.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gueltige_versionen() {
        assert!(is_valid_version(Some("131.0.2903.70")));
        assert!(!is_valid_version(Some("0.0.0.0")), "0.0.0.0 heisst laut Microsoft: nicht installiert");
        assert!(!is_valid_version(Some("")));
        assert!(!is_valid_version(Some("   ")));
        assert!(!is_valid_version(None));
    }

    #[test]
    fn irgendein_ort_reicht() {
        assert!(runtime_installed(&[None, None, Some("131.0.2903.70".into())], false), "nur für diesen Benutzer");
        assert!(runtime_installed(&[Some("130.0.1".into()), None, None], false), "für alle Benutzer");
        assert!(!runtime_installed(&[None, Some("0.0.0.0".into()), Some(String::new())], false));
        assert!(!runtime_installed(&[], false));
    }

    #[test]
    fn fixed_version_zaehlt() {
        assert!(runtime_installed(&[None, None, None], true));
    }

    #[test]
    fn meldung_schweizer_rechtschreibung() {
        assert!(!MISSING_TEXT.contains('ß') && !MISSING_TITLE.contains('ß'));
        assert!(DOWNLOAD_URL.starts_with("https://developer.microsoft.com/"));
    }
}
