//! Öffnen-Ziele der Checks – **nur über diese feste Liste**.
//!
//! Das Frontend schickt ausschliesslich eine ID (z. B. "storagesense"). Programm, Pfad und
//! Argumente stehen hier fest; Programme liegen immer in `%SystemRoot%\System32` (Pfad über
//! `GetSystemDirectoryW`, nie über PATH). Unbekannte IDs werden abgelehnt.

/// Was geöffnet wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// URI über das registrierte Protokoll (ms-settings:, windowsdefender:)
    Uri(&'static str),
    /// Programm in System32 + feste Argumente
    System32(&'static str, &'static str),
}

pub struct Target {
    pub id: &'static str,
    /// Für die Schaltfläche: „Speicheroptimierung öffnen“
    pub label: &'static str,
    pub kind: Kind,
}

/// Die feste Liste. Jeder Eintrag ist unter Windows 10 22H2 und 11 vorhanden
/// (Prüfung auf echten Geräten: siehe Testliste im PR).
pub const TARGETS: &[Target] = &[
    Target { id: "windowsupdate", label: "Windows Update öffnen", kind: Kind::Uri("ms-settings:windowsupdate") },
    Target { id: "updatehistory", label: "Updateverlauf öffnen", kind: Kind::Uri("ms-settings:windowsupdate-history") },
    Target { id: "storagesense", label: "Speicheroptimierung öffnen", kind: Kind::Uri("ms-settings:storagesense") },
    Target { id: "activation", label: "Aktivierung öffnen", kind: Kind::Uri("ms-settings:activation") },
    Target { id: "about", label: "Info (Geräteinfo) öffnen", kind: Kind::Uri("ms-settings:about") },
    Target { id: "recovery", label: "Neustart-Optionen öffnen", kind: Kind::Uri("ms-settings:recovery") },
    Target { id: "security", label: "Windows-Sicherheit öffnen", kind: Kind::Uri("windowsdefender:") },
    Target { id: "virus", label: "Viren- & Bedrohungsschutz öffnen", kind: Kind::Uri("windowsdefender://threat") },
    Target { id: "firewall", label: "Firewall & Netzwerkschutz öffnen", kind: Kind::Uri("windowsdefender://network") },
    Target { id: "devicesecurity", label: "Gerätesicherheit öffnen", kind: Kind::Uri("windowsdefender://devicesecurity") },
    Target { id: "devmgmt", label: "Geräte-Manager öffnen", kind: Kind::System32("devmgmt.msc", "") },
    Target { id: "eventvwr", label: "Ereignisanzeige öffnen", kind: Kind::System32("eventvwr.exe", "") },
    Target { id: "taskmgr", label: "Task-Manager öffnen", kind: Kind::System32("Taskmgr.exe", "") },
    Target { id: "bitlocker", label: "BitLocker-Verwaltung öffnen", kind: Kind::System32("control.exe", "/name Microsoft.BitLockerDriveEncryption") },
    Target { id: "tpm", label: "TPM-Verwaltung öffnen", kind: Kind::System32("tpm.msc", "") },
    Target { id: "msinfo", label: "Systeminformationen öffnen", kind: Kind::System32("msinfo32.exe", "") },
    // Leistung (Etappe 4): Hintergrund-Apps – Windows 11 pro App (Installierte Apps), Windows 10
    // globaler Schalter (Datenschutz → Hintergrund-Apps). URIs laut Microsoft „Launch the Windows
    // Settings app“; die Seite zeigt je nach Windows-Version nur das passende Ziel.
    Target { id: "appsfeatures", label: "Installierte Apps öffnen", kind: Kind::Uri("ms-settings:appsfeatures") },
    Target { id: "backgroundapps", label: "Hintergrund-Apps öffnen", kind: Kind::Uri("ms-settings:privacy-backgroundapps") },
    // Einrichten (Etappe 5): URIs laut „Launch the Windows Settings app“; App Installer: Link, den
    // Microsoft selbst auf der winget-Seite nennt (öffnet den Browser bzw. den Store – nur auf Klick).
    Target { id: "privacy", label: "Datenschutzeinstellungen öffnen", kind: Kind::Uri("ms-settings:privacy") },
    Target { id: "language", label: "Spracheinstellungen öffnen", kind: Kind::Uri("ms-settings:regionlanguage") },
    Target { id: "appinstaller", label: "App Installer im Store öffnen", kind: Kind::Uri("https://apps.microsoft.com/detail/9nblggh4nns1") },
];

pub fn target(id: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.id == id)
}

pub fn is_known(id: &str) -> bool {
    target(id).is_some()
}

/// Öffnet ein Ziel aus der Liste. Absichtlich KEIN async-Command (ShellExecute im
/// Hauptthread, wie `open_release_page`).
#[tauri::command]
pub fn checks_open(id: String) -> Result<(), String> {
    let t = target(&id).ok_or("Dieses Ziel wird aus Sicherheitsgründen nicht geöffnet.")?;
    imp::launch(t.kind).map_err(|e| format!("{} hat nicht geklappt: {e}", t.label.trim_end_matches(" öffnen")))
}

#[cfg(windows)]
mod imp {
    use super::Kind;
    use crate::winutil::wide;

    fn system_dir() -> Result<String, String> {
        use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
        let mut buf = [0u16; 260];
        // SAFETY: buf hat die angegebene Länge.
        let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n >= buf.len() {
            return Err("Systemordner nicht gefunden".into());
        }
        Ok(String::from_utf16_lossy(&buf[..n]))
    }

    pub fn launch(kind: Kind) -> Result<(), String> {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let (file, params) = match kind {
            // Webseiten nie mit Adminrechten (Regel 21) – erhöht öffnet der Explorer
            Kind::Uri(u) if u.starts_with("https://") => return crate::links::open_web(u),
            Kind::Uri(u) => (u.to_string(), String::new()),
            Kind::System32(exe, args) => (format!(r"{}\{exe}", system_dir()?), args.to_string()),
        };
        let verb = wide("open");
        let file_w = wide(&file);
        let params_w = wide(&params);
        // SAFETY: alle Strings nullterminiert und leben bis nach dem Aufruf.
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file_w.as_ptr(),
                if params.is_empty() { std::ptr::null() } else { params_w.as_ptr() },
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if r as isize > 32 {
            Ok(())
        } else {
            Err(format!("Windows meldet Fehler {}", r as isize))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Kind;
    pub fn launch(_kind: Kind) -> Result<(), String> {
        Err("nur unter Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbekannte_ids_abgelehnt() {
        for bad in ["", "cmd", "ms-settings:windowsupdate", "..\\cmd.exe", "taskmgr ", "TASKMGR", "regedit"] {
            assert!(target(bad).is_none(), "{bad}");
            assert!(checks_open(bad.into()).is_err());
        }
    }

    #[test]
    fn liste_sauber() {
        for (i, t) in TARGETS.iter().enumerate() {
            assert!(TARGETS[..i].iter().all(|o| o.id != t.id), "doppelt: {}", t.id);
            assert!(t.label.ends_with(" öffnen"));
            match t.kind {
                Kind::Uri(u) => assert!(u.starts_with("ms-settings:") || u.starts_with("windowsdefender:") || u == "https://apps.microsoft.com/detail/9nblggh4nns1", "{u}"),
                Kind::System32(exe, args) => {
                    assert!(!exe.contains(['\\', '/', ' ']), "{exe}");
                    assert!(!args.contains(['&', '|', '>', '<', '"']), "{args}");
                }
            }
        }
    }
}
