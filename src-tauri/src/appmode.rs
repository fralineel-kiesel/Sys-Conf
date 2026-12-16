//! Wie läuft diese Sys-Conf? (Etappe 7) – für das Update (welche Datei?) und das Deinstallieren
//! (was gehört dazu?).
//!
//! * **Portabel:** neben `sys-conf.exe` liegt `Sys-Conf-Daten` (wie paths.rs; auch schreibgeschützt).
//! * **Installiert:** der Ordner der exe ist der `InstallLocation` des Installers
//!   (`HKCU\…\Uninstall\Sys-Conf`, vom Tauri-NSIS-Installer geschrieben, in Anführungszeichen)
//!   und dort liegt `uninstall.exe`.
//! * **Lose exe:** alles andere (z. B. `sys-conf.exe` aus dem ZIP ohne Datenordner im Download-Ordner).
//!
//! Die Entscheidung (`decide`) ist rein und getestet; gelesen wird nur (Registry, Dateisystem).

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Schlüssel des Installers (Tauri-NSIS: `Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}`).
pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Sys-Conf";
/// Deinstaller im Installationsordner (Tauri-NSIS)
pub const UNINSTALLER: &str = "uninstall.exe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallMode {
    Installed,
    Portable,
    Loose,
}

/// `InstallLocation` aus der Registry → Pfad (Anführungszeichen und Endstrich weg).
pub fn clean_location(raw: &str) -> String {
    raw.trim().trim_matches('"').trim_end_matches(['\\', '/']).to_string()
}

/// Gleicher Ordner? Windows-Pfade: Gross/klein egal, Endstrich egal, / = \.
pub fn same_dir(a: &str, b: &str) -> bool {
    let n = |s: &str| clean_location(s).replace('/', "\\").to_lowercase();
    let (a, b) = (n(a), n(b));
    !a.is_empty() && a == b
}

/// Reine Entscheidung. `portable_dir_exists` hat Vorrang: Wer `Sys-Conf-Daten` neben die
/// exe legt, will portabel arbeiten – auch im Installationsordner.
pub fn decide(portable_dir_exists: bool, exe_dir: &str, install_location: Option<&str>, uninstaller_exists: bool) -> InstallMode {
    if portable_dir_exists {
        InstallMode::Portable
    } else if uninstaller_exists && install_location.is_some_and(|l| same_dir(l, exe_dir)) {
        InstallMode::Installed
    } else {
        InstallMode::Loose
    }
}

/// Alles, was man über diese Sys-Conf weiss.
#[derive(Debug, Clone)]
#[allow(dead_code)] // Pfade braucht das Deinstallieren (uninstall.rs)
pub struct Info {
    pub mode: InstallMode,
    pub exe: PathBuf,
    pub exe_dir: PathBuf,
    /// Installationsordner laut Registry (auch wenn DIESE exe nicht dort läuft)
    pub install_location: Option<PathBuf>,
}

/// Zustand jetzt lesen.
pub fn current() -> Result<Info, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Pfad von Sys-Conf unbekannt: {e}"))?;
    let exe_dir = exe.parent().map(Path::to_path_buf).ok_or("Ordner von Sys-Conf unbekannt.")?;
    let portable = exe_dir.join(crate::paths::PORTABLE_DIR).is_dir();
    let location = install_location();
    let uninstaller = exe_dir.join(UNINSTALLER).is_file();
    let mode = decide(portable, &exe_dir.to_string_lossy(), location.as_deref(), uninstaller);
    Ok(Info { mode, exe, exe_dir, install_location: location.map(PathBuf::from) })
}

/// InstallLocation des Installers (nur lesen). Zuerst HKCU (Installation für den Benutzer, so
/// baut Sys-Conf), dann HKLM (falls jemand den Installer für alle Benutzer gebaut hat).
#[cfg(windows)]
pub fn install_location() -> Option<String> {
    use crate::winreg::{read_string, Root};
    [Root::CurrentUser, Root::LocalMachine]
        .into_iter()
        .find_map(|root| read_string(root, UNINSTALL_KEY, "InstallLocation").ok().flatten())
        .map(|s| clean_location(&s))
        .filter(|s| !s.is_empty())
}

#[cfg(not(windows))]
pub fn install_location() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pfade_vergleichen() {
        assert_eq!(clean_location("\"C:\\Users\\a\\AppData\\Local\\Sys-Conf\""), "C:\\Users\\a\\AppData\\Local\\Sys-Conf");
        assert!(same_dir("\"C:\\Users\\A\\AppData\\Local\\Sys-Conf\"", "c:\\users\\a\\appdata\\local\\sys-conf\\"));
        assert!(!same_dir("C:\\Sys-Conf", "C:\\Sys-Conf2"));
        assert!(!same_dir("", ""), "leer ist nie gleich");
    }

    #[test]
    fn modus_entscheiden() {
        let inst = Some("\"C:\\Users\\a\\AppData\\Local\\Sys-Conf\"");
        assert_eq!(decide(false, "C:\\Users\\a\\AppData\\Local\\Sys-Conf", inst, true), InstallMode::Installed);
        assert_eq!(decide(false, "C:\\Users\\a\\AppData\\Local\\Sys-Conf", inst, false), InstallMode::Loose, "ohne uninstall.exe nie „installiert“");
        assert_eq!(decide(false, "E:\\Tools", inst, true), InstallMode::Loose, "andere exe, obwohl installiert");
        assert_eq!(decide(true, "E:\\Tools", inst, false), InstallMode::Portable);
        assert_eq!(decide(true, "C:\\Users\\a\\AppData\\Local\\Sys-Conf", inst, true), InstallMode::Portable, "Datenordner neben der exe hat Vorrang");
        assert_eq!(decide(false, "C:\\Downloads", None, false), InstallMode::Loose);
    }
}
