//! Bericht speichern (Bericht-Export): nativer Windows-Speichern-Dialog, Datei atomar
//! schreiben, danach Datei oder Ordner öffnen.
//!
//! * Dialog: `GetSaveFileNameW` direkt über windows-sys (kein Dialog-Plugin nötig –
//!   passend zur Regel „möglichst wenige Crates“). Läuft in einem eigenen Thread mit dem
//!   Hauptfenster als Besitzer, so bleibt die App bedienbar und der Dialog modal.
//! * Standardordner: portabel `Sys-Conf-Daten\Berichte` (wird angelegt), sonst „Dokumente“.
//! * Nur die Endungen `.html` und `.txt` sind erlaubt.
//! * Schreiben atomar (temporäre Datei, dann umbenennen) wie bei config.json, mit klaren
//!   Fehlermeldungen (kein Schreibrecht, Datenträger voll).
//! * Öffnen nur die zuletzt von Sys-Conf gespeicherte Datei – das Frontend schickt keinen Pfad.

use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Grösste erlaubte Berichtsgrösse (Schutz vor Unsinn; normale Berichte sind < 1 MB).
const MAX_BYTES: usize = 50 * 1024 * 1024;

#[derive(Default)]
pub struct ReportState {
    last: Mutex<Option<PathBuf>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedReport {
    pub path: String,
}

/// Format → Dateiendung. Nur "html" und "txt".
pub fn extension_for(format: &str) -> Result<&'static str, String> {
    match format {
        "html" => Ok("html"),
        "txt" | "text" => Ok("txt"),
        _ => Err("Unbekanntes Berichtsformat.".into()),
    }
}

/// Vorgeschlagener Dateiname: verbotene Zeichen weg, Endung passend erzwingen.
pub fn sanitize_name(name: &str, ext: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect();
    s = s.trim().trim_matches('.').to_string();
    // vorhandene Endung abschneiden, eigene anhängen
    if let Some(dot) = s.rfind('.') {
        if s[dot + 1..].eq_ignore_ascii_case("html") || s[dot + 1..].eq_ignore_ascii_case("txt") {
            s.truncate(dot);
        }
    }
    let s: String = s.chars().take(120).collect();
    let s = if s.trim().is_empty() { "Sys-Conf_Bericht".to_string() } else { s };
    format!("{s}.{ext}")
}

/// Gewählter Pfad muss auf .html bzw. .txt enden (ohne Gross/Klein).
pub fn check_extension(path: &Path, ext: &str) -> Result<(), String> {
    match path.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case(ext) => Ok(()),
        _ => Err(format!("Bitte als .{ext}-Datei speichern – andere Endungen sind nicht erlaubt.")),
    }
}

/// Fehler beim Schreiben → verständlicher Text.
pub fn io_error_text(e: &std::io::Error) -> String {
    // Windows-Fehlercodes: 5 Zugriff verweigert, 32 Datei in Gebrauch, 39/112 Datenträger voll
    match e.raw_os_error() {
        Some(39) | Some(112) => return "Der Bericht konnte nicht gespeichert werden: Der Datenträger ist voll.".into(),
        Some(32) => return "Der Bericht konnte nicht gespeichert werden: Die Datei ist in einem anderen Programm geöffnet.".into(),
        _ => {}
    }
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "Der Bericht konnte nicht gespeichert werden: Kein Schreibrecht in diesem Ordner.".into(),
        std::io::ErrorKind::NotFound => "Der Bericht konnte nicht gespeichert werden: Der Ordner existiert nicht.".into(),
        _ => format!("Der Bericht konnte nicht gespeichert werden: {e}"),
    }
}

/// Hauptfenster als Besitzer eines Dialogs (auch für das Modul Einrichten).
pub fn owner_window_pub(app: &tauri::AppHandle) -> isize {
    imp::owner_window(app)
}

/// Nativer Öffnen-Dialog (Preset importieren). Ok(None) = abgebrochen. `filter` im
/// OPENFILENAMEW-Format („Anzeige\0Muster\0…\0\0“).
pub fn open_dialog(owner: isize, title: &str, filter: &str) -> Result<Option<PathBuf>, String> {
    imp::open_dialog(owner, title, filter)
}

/// Atomar schreiben: erst `<datei>.tmp`, auf die Platte zwingen, dann umbenennen.
/// Bricht etwas ab, bleibt eine vorhandene Datei heil und keine Temp-Datei zurück.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(io_error_text(&e));
    }
    Ok(())
}

/// Ordner „Dokumente“ des aktuellen Kontos (auch für die Sicherung beim Deinstallieren).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn documents_dir() -> Option<PathBuf> {
    imp::documents_dir()
}

/// Standardordner: portabel `Sys-Conf-Daten\Berichte` (anlegen), sonst „Dokumente“.
fn default_dir() -> Option<PathBuf> {
    let loc = crate::paths::location();
    if loc.portable {
        if let Some(dir) = loc.dir.as_ref().map(|d| d.join("Berichte")) {
            if std::fs::create_dir_all(&dir).is_ok() {
                return Some(dir);
            }
        }
    }
    imp::documents_dir()
}

#[tauri::command]
pub async fn report_save(
    app: tauri::AppHandle,
    state: tauri::State<'_, ReportState>,
    format: String,
    file_name: String,
    content: String,
) -> Result<Option<SavedReport>, String> {
    let ext = extension_for(&format)?;
    if content.len() > MAX_BYTES {
        return Err("Der Bericht ist zu gross.".into());
    }
    let name = sanitize_name(&file_name, ext);
    let owner = imp::owner_window(&app);
    let chosen = crate::blocking(move || {
        let Some(path) = imp::save_dialog(owner, default_dir(), &name, ext)? else { return Ok(None) };
        check_extension(&path, ext)?;
        write_atomic(&path, content.as_bytes())?;
        Ok(Some(path))
    })
    .await?;
    let Some(path) = chosen else { return Ok(None) };
    *state.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(path.clone());
    Ok(Some(SavedReport { path: path.display().to_string() }))
}

/// Zuletzt gespeicherten Bericht (oder seinen Ordner) öffnen. Absichtlich KEIN async-Command
/// (ShellExecute im Hauptthread, wie beim Öffnen der Release-Seite).
#[tauri::command]
pub fn report_open(state: tauri::State<'_, ReportState>, folder: bool) -> Result<(), String> {
    let last = state.last.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let path = last.ok_or("Es wurde noch kein Bericht gespeichert.")?;
    let target = if folder { path.parent().map(Path::to_path_buf).ok_or("Ordner unbekannt.")? } else { path };
    crate::desktop::shell_open(&target.display().to_string()).map_err(|_| "Konnte nicht geöffnet werden.".into())
}

#[cfg(windows)]
mod imp {
    use crate::winutil::{from_wide, from_wide_ptr, wide};
    use std::path::PathBuf;

    /// Hauptfenster als Besitzer des Dialogs (als Zahl, damit es in den Thread darf).
    pub fn owner_window(app: &tauri::AppHandle) -> isize {
        use tauri::Manager;
        app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0)
    }

    pub fn documents_dir() -> Option<PathBuf> {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};
        let mut p: *mut u16 = std::ptr::null_mut();
        // SAFETY: p wird beschrieben und danach mit CoTaskMemFree freigegeben (auch bei Fehler laut Doku).
        let hr = unsafe { SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &mut p) };
        // SAFETY: p ist null oder ein nullterminierter String der API.
        let s = unsafe { from_wide_ptr(p) };
        // SAFETY: Speicher stammt von SHGetKnownFolderPath.
        unsafe { CoTaskMemFree(p as *const core::ffi::c_void) };
        (hr == 0 && !s.is_empty()).then(|| PathBuf::from(s))
    }

    /// Nativer Öffnen-Dialog: Datei muss existieren, nur lesen.
    pub fn open_dialog(owner: isize, title: &str, filter: &str) -> Result<Option<PathBuf>, String> {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            CommDlgExtendedError, GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        };
        let filter: Vec<u16> = filter.encode_utf16().collect();
        let mut file = vec![0u16; 1024];
        let title = wide(title);
        // SAFETY: reines C-Struct; alle nicht gesetzten Felder sind 0/null (erlaubt).
        let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner as *mut core::ffi::c_void;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = file.as_mut_ptr();
        ofn.nMaxFile = file.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
        // SAFETY: alle Zeiger leben bis nach dem Aufruf; file hat nMaxFile Zeichen Platz.
        if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
            // SAFETY: einfacher Aufruf. 0 = Benutzer hat abgebrochen.
            let code = unsafe { CommDlgExtendedError() };
            return if code == 0 { Ok(None) } else { Err(format!("Der Öffnen-Dialog konnte nicht geöffnet werden (Fehler {code}).")) };
        }
        let path = from_wide(&file);
        Ok((!path.is_empty()).then(|| PathBuf::from(path)))
    }

    /// Nativer Speichern-Dialog. Ok(None) = abgebrochen.
    pub fn save_dialog(owner: isize, dir: Option<PathBuf>, name: &str, ext: &str) -> Result<Option<PathBuf>, String> {
        use windows_sys::Win32::UI::Controls::Dialogs::{
            CommDlgExtendedError, GetSaveFileNameW, OFN_EXPLORER, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT,
            OFN_PATHMUSTEXIST, OPENFILENAMEW,
        };
        // Filter: Paare aus Anzeige und Muster, je mit 0 getrennt, am Ende doppelt 0
        let filter: Vec<u16> = if ext == "html" { "HTML-Datei (*.html)\0*.html\0\0" } else { "Textdatei (*.txt)\0*.txt\0\0" }
            .encode_utf16()
            .collect();
        let mut file = vec![0u16; 1024];
        let initial: Vec<u16> = name.encode_utf16().take(file.len() - 1).collect();
        file[..initial.len()].copy_from_slice(&initial);
        let dir_w = dir.map(|d| wide(&d.display().to_string()));
        let title = wide("Bericht speichern");
        let def_ext = wide(ext);
        // SAFETY: reines C-Struct; alle nicht gesetzten Felder sind 0/null (erlaubt).
        let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner as *mut core::ffi::c_void;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = file.as_mut_ptr();
        ofn.nMaxFile = file.len() as u32;
        ofn.lpstrInitialDir = dir_w.as_ref().map(|d| d.as_ptr()).unwrap_or(std::ptr::null());
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = def_ext.as_ptr(); // ohne getippte Endung wird sie ergänzt
        ofn.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
        // SAFETY: alle Zeiger leben bis nach dem Aufruf; file hat nMaxFile Zeichen Platz.
        if unsafe { GetSaveFileNameW(&mut ofn) } == 0 {
            // SAFETY: einfacher Aufruf. 0 = Benutzer hat abgebrochen.
            let code = unsafe { CommDlgExtendedError() };
            return if code == 0 { Ok(None) } else { Err(format!("Der Speichern-Dialog konnte nicht geöffnet werden (Fehler {code}).")) };
        }
        let path = from_wide(&file);
        Ok((!path.is_empty()).then(|| PathBuf::from(path)))
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::PathBuf;
    pub fn owner_window(_app: &tauri::AppHandle) -> isize {
        0
    }
    pub fn documents_dir() -> Option<PathBuf> {
        None
    }
    pub fn save_dialog(_owner: isize, _dir: Option<PathBuf>, _name: &str, _ext: &str) -> Result<Option<PathBuf>, String> {
        Err("Speichern gibt es nur unter Windows.".into())
    }
    pub fn open_dialog(_owner: isize, _title: &str, _filter: &str) -> Result<Option<PathBuf>, String> {
        Err("Öffnen gibt es nur unter Windows.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_html_und_txt() {
        assert_eq!(extension_for("html"), Ok("html"));
        assert_eq!(extension_for("txt"), Ok("txt"));
        assert_eq!(extension_for("text"), Ok("txt"));
        assert!(extension_for("exe").is_err());
        assert!(check_extension(Path::new(r"C:\Daten\bericht.html"), "html").is_ok());
        assert!(check_extension(Path::new(r"C:\Daten\BERICHT.HTML"), "html").is_ok());
        assert!(check_extension(Path::new(r"C:\Daten\bericht.txt"), "html").is_err());
        assert!(check_extension(Path::new(r"C:\Daten\bericht.html.exe"), "html").is_err());
        assert!(check_extension(Path::new(r"C:\Daten\bericht"), "txt").is_err());
    }

    #[test]
    fn dateiname_bereinigen() {
        assert_eq!(sanitize_name("Sys-Conf_LAPTOP-HR-07_2026-12-02.html", "html"), "Sys-Conf_LAPTOP-HR-07_2026-12-02.html");
        assert_eq!(sanitize_name("a<b>:c|d?.txt", "txt"), "a_b__c_d_.txt");
        assert_eq!(sanitize_name("bericht.html", "txt"), "bericht.txt", "Endung passend zum Format");
        assert_eq!(sanitize_name("..\\..\\boese", "html"), "_.._boese.html", "keine Pfadteile");
        assert_eq!(sanitize_name("   ", "html"), "Sys-Conf_Bericht.html");
        assert_eq!(sanitize_name(&"x".repeat(500), "txt").len(), 124);
    }

    #[test]
    fn atomar_schreiben() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("sysconf-report-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bericht.html");
        write_atomic(&file, "<p>Grüezi</p>".as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "<p>Grüezi</p>");
        write_atomic(&file, b"neu").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "neu", "vorhandene Datei ersetzt");
        assert!(!dir.join("bericht.html.tmp").exists(), "keine Temp-Datei übrig");
        // Ordner fehlt → klare Meldung, nichts übrig
        let err = write_atomic(&dir.join("fehlt").join("x.txt"), b"x").unwrap_err();
        assert!(err.contains("existiert nicht"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fehlermeldungen() {
        assert!(io_error_text(&std::io::Error::from_raw_os_error(112)).contains("voll"));
        assert!(io_error_text(&std::io::Error::from_raw_os_error(39)).contains("voll"));
        assert!(io_error_text(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)).contains("Schreibrecht"));
    }
}
