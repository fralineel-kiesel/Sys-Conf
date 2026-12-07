//! System-Infos: Hostname, Admin-Rechte, Neustart als Administrator.

use tauri::{AppHandle, Manager};

/// Computername (wie bei `hostname` in der Konsole).
#[tauri::command]
pub fn get_hostname() -> String {
    // Unter Windows ist COMPUTERNAME immer gesetzt, unter Linux meist HOSTNAME.
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unbekannt".into())
}

/// Läuft die App mit Administratorrechten (UAC-"erhöht")?
#[tauri::command]
pub fn is_admin() -> bool {
    imp::is_elevated()
}

/// Ansichten, auf denen die neu gestartete App landen darf (`--view=<id>`).
/// Feste Liste: Das Frontend wählt nur eine ID, das Backend baut das Argument.
pub const START_VIEWS: &[&str] = &["overview", "infos", "temps", "net", "checks", "power", "settings"];

/// Prüft eine gewünschte Start-Ansicht gegen die feste Liste.
pub fn check_view(view: &str) -> Option<&'static str> {
    START_VIEWS.iter().copied().find(|v| *v == view)
}

/// Start-Ansicht aus der Befehlszeile (`--view=temps`), nur Werte aus `START_VIEWS`.
pub fn view_from_args<I: IntoIterator<Item = String>>(args: I) -> Option<&'static str> {
    args.into_iter().find_map(|a| a.strip_prefix("--view=").and_then(check_view))
}

/// Mit welcher Ansicht soll das Frontend starten? (nach „Als Administrator neu starten“)
#[tauri::command]
pub fn get_start_view() -> Option<&'static str> {
    view_from_args(std::env::args().skip(1))
}

/// Startet die App mit "Als Administrator ausführen" neu.
/// Bei Erfolg wird die aktuelle Instanz beendet. Bricht der Benutzer den
/// UAC-Dialog ab, kommt eine Fehlermeldung zurück und die App läuft weiter.
/// `view` = Ansicht, auf der die neue Instanz landen soll (nur aus `START_VIEWS`).
///
/// Hinweis: Absichtlich KEIN async-Command – so läuft der Aufruf im
/// Hauptthread, in dem COM bereits initialisiert ist (ShellExecute braucht das).
#[tauri::command]
pub fn restart_as_admin(app: AppHandle, view: Option<String>) -> Result<(), String> {
    let arg = view.as_deref().and_then(check_view).map(|v| format!("--view={v}"));
    imp::relaunch_elevated(arg.as_deref())?;
    // Laufende Prozesse (z. B. ping -t) sauber beenden, dann App schliessen.
    app.state::<crate::runner::Runner>().kill_all();
    app.exit(0);
    Ok(())
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    pub fn is_elevated() -> bool {
        // SAFETY: Standard-Abfolge Token öffnen → abfragen → schliessen.
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut ret_len = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut _ as *mut core::ffi::c_void,
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    /// Rust-String → nullterminierter UTF-16-String für die Windows-API.
    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn relaunch_elevated(arg: Option<&str>) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("Programmpfad unbekannt: {e}"))?;
        let exe_w = wide(exe.as_os_str());
        let verb = wide(std::ffi::OsStr::new("runas"));
        // Argument stammt nur aus check_view (feste Liste, keine Leerzeichen/Anführungszeichen)
        let params = arg.map(|a| wide(std::ffi::OsStr::new(a)));
        // SAFETY: Alle Strings sind nullterminiert und leben bis nach dem Aufruf.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                exe_w.as_ptr(),
                params.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // Laut Doku: Rückgabewert > 32 bedeutet Erfolg.
        if result as isize > 32 {
            Ok(())
        } else {
            Err("Der Neustart als Administrator wurde abgebrochen oder ist fehlgeschlagen.".into())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_elevated() -> bool {
        // Einfacher Fallback: Benutzer "root"?
        std::env::var("USER").map(|u| u == "root").unwrap_or(false)
    }

    pub fn relaunch_elevated(_arg: Option<&str>) -> Result<(), String> {
        Err("Neustart als Administrator gibt es nur unter Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_ansicht_nur_aus_der_liste() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(view_from_args(args(&["--view=temps"])), Some("temps"));
        assert_eq!(view_from_args(args(&["--tray", "--view=checks"])), Some("checks"));
        assert_eq!(view_from_args(args(&["--view=../../x"])), None);
        assert_eq!(view_from_args(args(&["--view=temps --evil"])), None);
        assert_eq!(view_from_args(args(&["--view"])), None);
        assert_eq!(check_view("power"), Some("power"));
        assert_eq!(check_view("setup"), None, "nicht gebaute Module nicht");
    }
}
