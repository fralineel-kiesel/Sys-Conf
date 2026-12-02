//! Wo speichert Sys-Conf seine Daten? – portabler Modus oder installiert.
//!
//! * **Portabel:** Liegt neben `sys-conf.exe` ein Ordner `Sys-Conf-Daten`, kommt
//!   alles dorthin: `config.json` und der WebView2-Datenordner (`WebView2\`, darin
//!   localStorage = Darstellungs-Einstellungen). So reisen Einstellungen, IP-Profile,
//!   WoL-Geräte usw. auf dem USB-Stick mit, und auf fremden PCs bleibt kaum etwas zurück.
//! * **Installiert (Standard):** `%APPDATA%\Sys-Conf` für config.json, der WebView2
//!   nimmt seinen Standardordner (`%LOCALAPPDATA%\app.sysconf.desktop`).
//! * **Ordner nicht beschreibbar** (z. B. schreibgeschützter Stick): Hinweis und
//!   Rückfall auf %APPDATA%.
//!
//! Entschieden wird EINMAL beim Start (`location()`), bevor das Fenster entsteht –
//! der WebView2-Ordner lässt sich danach nicht mehr ändern.
//! Die Entscheidung selbst (`decide`) ist reine Logik und getestet.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Name des Ordners neben der .exe, der den portablen Modus einschaltet.
pub const PORTABLE_DIR: &str = "Sys-Conf-Daten";
/// Unterordner für die WebView2-Daten im portablen Modus.
const WEBVIEW_DIR: &str = "WebView2";

/// Was beim Prüfen des portablen Ordners herauskam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// Kein Ordner (oder eine Datei mit diesem Namen) → normaler Modus
    Missing,
    /// Ordner da und beschreibbar → portabel
    Writable,
    /// Ordner da, aber Schreiben klappt nicht → Hinweis + Rückfall
    ReadOnly,
}

/// Ergebnis der Entscheidung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub portable: bool,
    /// Ordner für config.json (None = auch %APPDATA% unbekannt)
    pub dir: Option<PathBuf>,
    /// WebView2-Datenordner; None = Standard von Windows
    pub webview_dir: Option<PathBuf>,
    pub notice: Option<String>,
}

/// Reine Entscheidung (ohne Dateisystem, darum testbar).
/// `portable_dir`: Pfad von `Sys-Conf-Daten` neben der .exe (None = .exe-Pfad unbekannt).
pub fn decide(portable_dir: Option<&Path>, probe: Probe, installed: Result<PathBuf, String>) -> Decision {
    match (portable_dir, probe) {
        (Some(dir), Probe::Writable) => Decision {
            portable: true,
            dir: Some(dir.to_path_buf()),
            webview_dir: Some(dir.join(WEBVIEW_DIR)),
            notice: None,
        },
        (Some(dir), Probe::ReadOnly) => {
            let (dir_ok, err) = split(installed);
            Decision {
                portable: false,
                dir: dir_ok,
                webview_dir: None,
                notice: Some(match err {
                    None => format!(
                        "Der Ordner „{}“ ist nicht beschreibbar (z. B. schreibgeschützter USB-Stick) – \
                         Sys-Conf speichert stattdessen in %APPDATA%\\Sys-Conf.",
                        dir.display()
                    ),
                    Some(e) => format!("Der Ordner „{}“ ist nicht beschreibbar, und {e}", dir.display()),
                }),
            }
        }
        _ => {
            let (dir_ok, err) = split(installed);
            Decision { portable: false, dir: dir_ok, webview_dir: None, notice: err }
        }
    }
}

fn split(r: Result<PathBuf, String>) -> (Option<PathBuf>, Option<String>) {
    match r {
        Ok(p) => (Some(p), None),
        Err(e) => (None, Some(e)),
    }
}

/// Normaler Datenordner: %APPDATA%\Sys-Conf (Windows), sonst
/// $XDG_CONFIG_HOME/sys-conf bzw. ~/.config/sys-conf.
pub fn installed_dir() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        let appdata = std::env::var_os("APPDATA").ok_or("der Ordner %APPDATA% ist unbekannt.")?;
        Ok(PathBuf::from(appdata).join("Sys-Conf"))
    }
    #[cfg(not(windows))]
    {
        if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
            return Ok(PathBuf::from(x).join("sys-conf"));
        }
        let home = std::env::var_os("HOME").ok_or("der Home-Ordner ist unbekannt.")?;
        Ok(PathBuf::from(home).join(".config").join("sys-conf"))
    }
}

/// Ordner wirklich prüfen: existiert er, und lässt sich eine Datei anlegen?
/// (Schreibschutz erkennt man zuverlässig nur durch Ausprobieren.)
pub fn probe(dir: &Path) -> Probe {
    if !dir.is_dir() {
        return Probe::Missing;
    }
    let test = dir.join(".sys-conf-schreibtest");
    match std::fs::write(&test, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(&test);
            Probe::Writable
        }
        Err(_) => Probe::ReadOnly,
    }
}

static LOCATION: OnceLock<Decision> = OnceLock::new();

/// Entscheidung beim ersten Aufruf treffen und merken (gilt bis zum Beenden).
pub fn location() -> &'static Decision {
    LOCATION.get_or_init(|| {
        let portable_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.join(PORTABLE_DIR)));
        let p = portable_dir.as_deref().map(probe).unwrap_or(Probe::Missing);
        decide(portable_dir.as_deref(), p, installed_dir())
    })
}

/// Ordner für config.json.
pub fn data_dir() -> Result<PathBuf, String> {
    location()
        .dir
        .clone()
        .ok_or_else(|| location().notice.clone().unwrap_or_else(|| "Datenordner unbekannt.".into()))
}

/// Antwort von `get_data_location` (Anzeige in den Einstellungen).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataLocation {
    pub portable: bool,
    pub dir: String,
    pub notice: Option<String>,
    pub webview_dir: Option<String>,
}

#[tauri::command]
pub fn get_data_location() -> DataLocation {
    let d = location();
    DataLocation {
        portable: d.portable,
        dir: d.dir.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
        notice: d.notice.clone(),
        webview_dir: d.webview_dir.as_ref().map(|p| p.display().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn appdata() -> Result<PathBuf, String> {
        Ok(PathBuf::from("/benutzer/appdata/Sys-Conf"))
    }

    #[test]
    fn ohne_ordner_normaler_modus() {
        let stick = PathBuf::from("/stick/Sys-Conf-Daten");
        let d = decide(Some(&stick), Probe::Missing, appdata());
        assert!(!d.portable);
        assert_eq!(d.dir, appdata().ok());
        assert_eq!(d.webview_dir, None, "WebView2 nimmt seinen Standardordner");
        assert_eq!(d.notice, None);
    }

    #[test]
    fn mit_ordner_portabel() {
        let stick = PathBuf::from("/stick/Sys-Conf-Daten");
        let d = decide(Some(&stick), Probe::Writable, appdata());
        assert!(d.portable);
        assert_eq!(d.dir.as_deref(), Some(stick.as_path()));
        assert_eq!(d.webview_dir, Some(stick.join("WebView2")));
        assert_eq!(d.notice, None);
    }

    #[test]
    fn schreibgeschuetzt_rueckfall_mit_hinweis() {
        let stick = PathBuf::from("/stick/Sys-Conf-Daten");
        let d = decide(Some(&stick), Probe::ReadOnly, appdata());
        assert!(!d.portable);
        assert_eq!(d.dir, appdata().ok(), "Rückfall auf %APPDATA%");
        assert_eq!(d.webview_dir, None);
        assert!(d.notice.unwrap().contains("nicht beschreibbar"));
    }

    #[test]
    fn exe_pfad_unbekannt() {
        let d = decide(None, Probe::Writable, appdata());
        assert!(!d.portable);
        assert_eq!(d.dir, appdata().ok());
    }

    #[test]
    fn appdata_unbekannt() {
        let d = decide(None, Probe::Missing, Err("der Ordner %APPDATA% ist unbekannt.".into()));
        assert_eq!(d.dir, None);
        assert!(d.notice.is_some());
    }

    #[test]
    fn probe_echt() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("sysconf-probe-{nanos}"));
        let dir = base.join(PORTABLE_DIR);
        assert_eq!(probe(&dir), Probe::Missing);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(&dir, b"datei statt ordner").unwrap();
        assert_eq!(probe(&dir), Probe::Missing, "eine Datei mit dem Namen zählt nicht");
        std::fs::remove_file(&dir).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(probe(&dir), Probe::Writable);
        assert!(!dir.join(".sys-conf-schreibtest").exists(), "Testdatei wird wieder gelöscht");
        let _ = std::fs::remove_dir_all(&base);
    }
}
