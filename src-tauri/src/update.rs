//! Update von Sys-Conf (Etappe 7): neueste Version abfragen und auf Klick herunterladen.
//! Sys-Conf **installiert und startet nie** etwas – die Datei landet im Download-Ordner, den Rest
//! macht der Benutzer.
//!
//! Sicherheitsregel 24 (CLAUDE.md):
//! * Nur das eigene Repository (`REPO_OWNER/REPO_NAME`): Abfrage `releases/latest` auf `api.github.com`,
//!   Download nur von `https://github.com/<owner>/<repo>/releases/download/<tag>/<name>` und den
//!   Speicher-Hosts von GitHub (Weiterleitungen werden selbst geprüft, http.rs).
//! * Das Frontend schickt **keine** Adresse und keinen Dateinamen – nur „prüfen“ bzw. „herunterladen“.
//! * Nur neuere Versionen (kein Downgrade), höchstens 100 MB, Zeitlimits.
//! * **SHA-256** gegen das Feld `digest` der Release-Datei (GitHub rechnet es beim Hochladen aus).
//!   Fehlt es oder passt es nicht: Datei weg, Meldung.
//! * Ziel: Download-Ordner (Known Folder), zuerst `<name>.part`, nie etwas überschreiben
//!   („name (1).zip“ …). Die Datei bekommt die Internet-Markierung (`Zone.Identifier`, ZoneId=3),
//!   damit Windows (SmartScreen, Office, Virenschutz) sie wie einen Browser-Download behandelt.
//!
//! Ehrlich: Die Prüfsumme schützt vor beschädigten oder unterwegs veränderten Dateien. Wer das
//! GitHub-Konto übernimmt, kann Datei UND Prüfsumme austauschen – davor schützt sie nicht.
//!
//! Reine Logik (Versionen, Auswahl der Datei, Prüfungen, Dateinamen) ist getestet; die
//! Windows-Schicht (Download-Ordner, Datei, Markierung, Umbenennen) ist dünn.

use crate::appmode::InstallMode;
use crate::desktop::{REPO_NAME, REPO_OWNER};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering as CmpOrdering;
use std::sync::atomic::{AtomicBool, Ordering};

/// Einzige Abfrage-Adresse (wird im Test mit REPO_OWNER/REPO_NAME verglichen).
pub const API_URL: &str = "https://api.github.com/repos/fralineel-kiesel/sys-conf/releases/latest";
pub const API_HOSTS: &[&str] = &["api.github.com"];
/// Download: Release-Seite + Speicher-Hosts von GitHub (gleiche wie bei PawnIO)
pub const DOWNLOAD_HOSTS: &[&str] = &["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
pub const MAX_ASSET_BYTES: u64 = 100 * 1024 * 1024;
const MAX_API_BYTES: u64 = 1024 * 1024;
const ACCEPT: &str = "application/vnd.github+json";

/// 404 von `releases/latest`: es gibt keine veröffentlichte Version (Entwürfe und Vorabversionen zählen dort nicht).
pub const NO_RELEASE: &str = "Noch kein Release veröffentlicht (Entwürfe und Vorabversionen zählen nicht).";
pub const RATE_LIMIT: &str = "GitHub-Abfragelimit erreicht – bitte später erneut versuchen.";
pub const NO_DIGEST: &str = "GitHub liefert für diese Datei keine Prüfsumme – Sys-Conf lädt sie darum nicht herunter. Bitte von der Release-Seite laden.";
pub const HASH_MISMATCH: &str = "Die heruntergeladene Datei passt nicht zur Prüfsumme von GitHub. Sie wurde gelöscht. Bitte später erneut versuchen.";

// ---------------------------------------------------------------------------
// Versionen (gleiche Regeln wie src/update.ts, SemVer)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// Vorabversion („beta.2“ → ["beta","2"]); leer = finale Version
    pub pre: Vec<String>,
}

/// "v0.9.0", "1.0.0-beta.2+build" → Version; alles andere → None.
pub fn parse_version(raw: &str) -> Option<Version> {
    let s = raw.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let s = s.split('+').next()?;
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let mut it = core.split('.');
    let mut num = || -> Option<u64> {
        let p = it.next()?;
        (!p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok()).flatten()
    };
    let (major, minor, patch) = (num()?, num()?, num()?);
    if it.next().is_some() {
        return None;
    }
    let pre: Vec<String> = match pre {
        Some(p) if !p.is_empty() && p.split('.').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) => p.split('.').map(String::from).collect(),
        Some(_) => return None,
        None => Vec::new(),
    };
    Some(Version { major, minor, patch, pre })
}

pub fn compare(a: &Version, b: &Version) -> CmpOrdering {
    let core = (a.major, a.minor, a.patch).cmp(&(b.major, b.minor, b.patch));
    if core != CmpOrdering::Equal {
        return core;
    }
    // Finale Version ist neuer als jede Vorabversion
    match (a.pre.is_empty(), b.pre.is_empty()) {
        (true, true) => return CmpOrdering::Equal,
        (true, false) => return CmpOrdering::Greater,
        (false, true) => return CmpOrdering::Less,
        _ => {}
    }
    for i in 0..a.pre.len().max(b.pre.len()) {
        let (x, y) = match (a.pre.get(i), b.pre.get(i)) {
            (None, _) => return CmpOrdering::Less,
            (_, None) => return CmpOrdering::Greater,
            (Some(x), Some(y)) => (x, y),
        };
        let nx = x.bytes().all(|c| c.is_ascii_digit());
        let ny = y.bytes().all(|c| c.is_ascii_digit());
        let o = match (nx, ny) {
            (true, true) => x.parse::<u64>().unwrap_or(0).cmp(&y.parse::<u64>().unwrap_or(0)),
            (true, false) => CmpOrdering::Less,
            (false, true) => CmpOrdering::Greater,
            _ => x.cmp(y),
        };
        if o != CmpOrdering::Equal {
            return o;
        }
    }
    CmpOrdering::Equal
}

/// Ist `latest` echt neuer als `current`? Ungültig → nein (nie ein „Update“ auf Unklares).
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => compare(&a, &b) == CmpOrdering::Greater,
        _ => false,
    }
}

fn version_text(v: &Version) -> String {
    let mut s = format!("{}.{}.{}", v.major, v.minor, v.patch);
    if !v.pre.is_empty() {
        s.push('-');
        s.push_str(&v.pre.join("."));
    }
    s
}

// ---------------------------------------------------------------------------
// Antwort der API
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct ApiAsset {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiRelease {
    pub tag_name: String,
    #[serde(default)]
    pub html_url: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<ApiAsset>,
}

/// Welche Datei passt zu dieser Sys-Conf?
/// Installiert → `…-setup.exe`, portabel → `…_portable.zip`, lose exe → genau `sys-conf.exe`.
pub fn asset_matches(name: &str, mode: InstallMode) -> bool {
    let n = name.to_ascii_lowercase();
    match mode {
        InstallMode::Installed => n.ends_with("-setup.exe"),
        InstallMode::Portable => n.ends_with("_portable.zip"),
        InstallMode::Loose => n == "sys-conf.exe",
    }
}

/// Genau eine passende Datei – keine oder mehrere → nichts laden (nie raten).
pub fn pick_asset(assets: &[ApiAsset], mode: InstallMode) -> Result<&ApiAsset, String> {
    let mut it = assets.iter().filter(|a| asset_matches(&a.name, mode));
    match (it.next(), it.next()) {
        (Some(a), None) => Ok(a),
        (None, _) => Err(format!("Im Release fehlt die Datei für diese Sys-Conf ({}).", mode_file_text(mode))),
        (Some(_), Some(_)) => Err("Im Release gibt es mehrere passende Dateien – Sys-Conf lädt darum nichts. Bitte von der Release-Seite laden.".into()),
    }
}

fn mode_file_text(mode: InstallMode) -> &'static str {
    match mode {
        InstallMode::Installed => "Installer …-setup.exe",
        InstallMode::Portable => "portables ZIP …_portable.zip",
        InstallMode::Loose => "sys-conf.exe",
    }
}

/// Dateiname aus dem Release: nur Buchstaben, Ziffern, `. _ -`, kein Pfad, nicht mit Punkt beginnend.
pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && !name.contains("..")
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// `sha256:<64 hex>` → Hex (klein). Alles andere (fehlt, anderer Algorithmus) → None.
pub fn parse_digest(d: Option<&str>) -> Option<String> {
    let hex = d?.trim().strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

/// Geprüfter Download-Auftrag – entsteht nur hier, nie aus dem Frontend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub version: String,
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Datei prüfen: Name, Adresse (eigenes Repo, gleicher Tag), Grösse, Prüfsumme.
pub fn check_asset(a: &ApiAsset, tag: &str, version: &str) -> Result<Planned, String> {
    if !safe_name(&a.name) || !safe_name(tag) {
        return Err("Ungewöhnlicher Dateiname im Release – Sys-Conf lädt ihn nicht.".into());
    }
    let expected = format!("https://github.com/{REPO_OWNER}/{REPO_NAME}/releases/download/{tag}/{}", a.name);
    if a.browser_download_url != expected {
        return Err("Die Download-Adresse gehört nicht zum Release von Sys-Conf – abgelehnt.".into());
    }
    if a.size == 0 || a.size > MAX_ASSET_BYTES {
        return Err("Die Datei ist leer oder grösser als 100 MB – abgelehnt.".into());
    }
    let sha256 = parse_digest(a.digest.as_deref()).ok_or(NO_DIGEST)?;
    Ok(Planned { version: version.into(), name: a.name.clone(), url: expected, size: a.size, sha256 })
}

/// Ergebnis der Prüfung (für die Karte „Updates“).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    /// Release-Seite (nur eigene, sonst Standard)
    pub release_url: String,
    pub mode: InstallMode,
    /// Datei, die „Herunterladen“ holen würde
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
    /// Warum nicht heruntergeladen werden kann (Datei fehlt, keine Prüfsumme …)
    pub problem: Option<String>,
    /// Zwei Sätze: wie man die alte Version ersetzt (je nach Installationsart)
    pub hint: String,
}

/// API-Antwort (JSON) auswerten: rein, getestet.
pub fn evaluate(json: &str, current: &str, mode: InstallMode) -> Result<(UpdateInfo, Option<Planned>), String> {
    let r: ApiRelease = serde_json::from_str(json).map_err(|_| "Unerwartete Antwort von GitHub.".to_string())?;
    let v = parse_version(&r.tag_name).filter(|_| !r.draft && !r.prerelease).ok_or("Unerwartete Antwort von GitHub (keine gültige Version).")?;
    let latest = version_text(&v);
    let default_page = format!("https://github.com/{REPO_OWNER}/{REPO_NAME}/releases/latest");
    let release_url = r.html_url.filter(|u| crate::desktop::is_release_url(u)).unwrap_or(default_page);
    let newer = is_newer(&latest, current);
    let mut info = UpdateInfo { current: current.into(), latest: latest.clone(), newer, release_url, mode, asset_name: None, asset_size: None, problem: None, hint: replace_hint(mode).into() };
    if !newer {
        return Ok((info, None));
    }
    let planned = pick_asset(&r.assets, mode).and_then(|a| {
        info.asset_name = Some(a.name.clone());
        info.asset_size = Some(a.size);
        check_asset(a, &r.tag_name, &latest)
    });
    match planned {
        Ok(p) => Ok((info, Some(p))),
        Err(e) => {
            info.problem = Some(e);
            Ok((info, None))
        }
    }
}

/// Fehler der Abfrage → verständlicher Satz.
pub fn api_error_text(status: Option<u32>, message: &str) -> String {
    match status {
        Some(404) => NO_RELEASE.into(),
        Some(403) | Some(429) => RATE_LIMIT.into(),
        Some(s) => format!("GitHub antwortet mit Status {s}."),
        None => message.into(),
    }
}

/// Freier Dateiname im Ziel: „a.zip“, sonst „a (1).zip“ … „a (99).zip“. `taken` prüft Datei UND `.part`.
pub fn unique_name(name: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    if !taken(name) {
        return Some(name.to_string());
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (1..100).map(|n| format!("{stem} ({n}){ext}")).find(|c| !taken(c))
}

/// Inhalt des Datenstroms `Zone.Identifier` (wie ihn Browser schreiben): Zone 3 = Internet.
pub fn zone_identifier(release_url: &str, host_url: &str) -> String {
    format!("[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl={release_url}\r\nHostUrl={host_url}\r\n")
}

/// Zwei Sätze: wie ersetzt man die alte Version? (Karte und Ergebnis)
pub fn replace_hint(mode: InstallMode) -> &'static str {
    match mode {
        InstallMode::Installed => "Sys-Conf schliessen und den Installer starten – er ersetzt die alte Version, Einstellungen und Daten bleiben. Windows fragt beim Start eventuell nach (SmartScreen), weil die Datei nicht signiert ist.",
        InstallMode::Portable => "Sys-Conf schliessen, das ZIP entpacken und nur die neue sys-conf.exe über die alte kopieren. Den Ordner Sys-Conf-Daten daneben behalten – darin liegen Einstellungen und Profile.",
        InstallMode::Loose => "Sys-Conf schliessen und die alte sys-conf.exe durch die neue ersetzen. Einstellungen liegen in %APPDATA%\\Sys-Conf und bleiben erhalten.",
    }
}

// ---------------------------------------------------------------------------
// Ablauf
// ---------------------------------------------------------------------------

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Nur ein Download gleichzeitig.
struct BusyGuard;
impl BusyGuard {
    fn take() -> Result<BusyGuard, String> {
        if BUSY.swap(true, Ordering::SeqCst) {
            return Err("Es läuft bereits ein Download.".into());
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    /// "done" | "cancelled" | "failed"
    pub outcome: &'static str,
    pub message: String,
    pub file_name: Option<String>,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub done: u64,
    pub total: Option<u64>,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::winutil::wide;
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// Zuletzt heruntergeladene Datei (für „Ordner öffnen“) – setzt nur das Backend.
    pub static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

    pub fn api_get() -> Result<String, String> {
        let policy = crate::http::Policy { hosts: API_HOSTS, max_bytes: MAX_API_BYTES, cancel: &AtomicBool::new(false), accept: Some(ACCEPT) };
        let mut body = Vec::new();
        crate::http::get(API_URL, &policy, &mut |c| {
            body.extend_from_slice(c);
            Ok(())
        }, &mut |_, _| {})
        .map_err(|e| api_error_text(e.status, &e.message))?;
        String::from_utf8(body).map_err(|_| "Unerwartete Antwort von GitHub.".into())
    }

    pub fn downloads_dir() -> Result<PathBuf, String> {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};
        let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
        // SAFETY: p wird von der Funktion gesetzt und unten mit CoTaskMemFree freigegeben (auch bei Fehler).
        let hr = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, 0, std::ptr::null_mut(), &mut p) };
        // SAFETY: p ist null oder ein gültiger String der Shell.
        let s = unsafe { crate::winutil::from_wide_ptr(p) };
        // SAFETY: Speicher stammt von SHGetKnownFolderPath.
        unsafe { CoTaskMemFree(p as *const core::ffi::c_void) };
        if hr < 0 || s.is_empty() {
            return Err("Der Download-Ordner ist unbekannt.".into());
        }
        Ok(PathBuf::from(s))
    }

    /// Umbenennen OHNE Ersetzen (std::fs::rename würde unter Windows überschreiben).
    fn move_no_replace(from: &Path, to: &Path) -> bool {
        use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
        let (a, b) = (wide(&from.to_string_lossy()), wide(&to.to_string_lossy()));
        // SAFETY: zwei nullterminierte Pfade; ohne MOVEFILE_REPLACE_EXISTING scheitert es, wenn das Ziel existiert.
        unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), MOVEFILE_WRITE_THROUGH) != 0 }
    }

    /// Teildatei löschen, wenn etwas schiefgeht (nur genau diese, nie etwas anderes).
    struct PartGuard(Option<PathBuf>);
    impl Drop for PartGuard {
        fn drop(&mut self) {
            if let Some(p) = self.0.take() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    pub fn download(emit: &dyn Fn(DownloadProgress)) -> Result<DownloadResult, String> {
        let _busy = BusyGuard::take()?;
        let mode = crate::appmode::current()?.mode;
        // Frisch abfragen: geladen wird genau, was GitHub JETZT als neueste Version meldet
        let (info, planned) = evaluate(&api_get()?, env!("CARGO_PKG_VERSION"), mode)?;
        if !info.newer {
            return Ok(DownloadResult { outcome: "failed", message: format!("Keine neuere Version (installiert: v{}, neueste: v{}).", info.current, info.latest), file_name: None, hint: None });
        }
        let p = planned.ok_or_else(|| info.problem.clone().unwrap_or_else(|| "Keine passende Datei im Release.".into()))?;
        let dir = downloads_dir()?;
        let taken = |n: &str| dir.join(n).exists() || dir.join(format!("{n}.part")).exists();
        let name = unique_name(&p.name, taken).ok_or("Im Download-Ordner gibt es schon zu viele Dateien mit diesem Namen.")?;
        let part = dir.join(format!("{name}.part"));
        // create_new: nie eine bestehende Datei öffnen; share_mode(0): niemand liest mit, solange wir schreiben
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&part)
            .map_err(|e| format!("Datei im Download-Ordner nicht anlegbar: {e}"))?;
        let mut guard = PartGuard(Some(part.clone()));
        let mut hasher = crate::sha256::Sha256::default();
        let policy = crate::http::Policy { hosts: DOWNLOAD_HOSTS, max_bytes: p.size, cancel: &CANCEL, accept: None };
        let r = crate::http::get(&p.url, &policy, &mut |chunk| {
            hasher.update(chunk);
            file.write_all(chunk).map_err(|e| format!("Schreiben gescheitert: {e}"))
        }, &mut |done, total| emit(DownloadProgress { done, total: total.or(Some(p.size)) }));
        if let Err(e) = r {
            drop(file);
            if CANCEL.load(Ordering::SeqCst) {
                return Ok(DownloadResult { outcome: "cancelled", message: "Abgebrochen – die Teildatei wurde gelöscht.".into(), file_name: None, hint: None });
            }
            return Err(e.message);
        }
        file.sync_all().map_err(|e| format!("Schreiben gescheitert: {e}"))?;
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        drop(file);
        let hash = crate::sha256::hex(&hasher.finish());
        if len != p.size || hash != p.sha256 {
            return Err(HASH_MISMATCH.into());
        }
        // Internet-Markierung wie ein Browser (Mark of the Web). Klappt das nicht (z. B. FAT32), keine Datei.
        let ads = format!("{}:Zone.Identifier", part.display());
        std::fs::write(&ads, zone_identifier(&info.release_url, &p.url)).map_err(|_| "Die Internet-Markierung liess sich nicht setzen (Download-Ordner auf FAT32?). Die Datei wurde gelöscht.".to_string())?;
        // .part → Endname, nie überschreiben (falls inzwischen eine gleichnamige Datei erschien: nächster Name)
        let mut final_name = name.clone();
        for _ in 0..5 {
            let target = dir.join(&final_name);
            if move_no_replace(&part, &target) {
                guard.0 = None;
                *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(target);
                return Ok(DownloadResult {
                    outcome: "done",
                    message: format!("v{} heruntergeladen: {final_name} im Download-Ordner (Prüfsumme stimmt).", p.version),
                    file_name: Some(final_name),
                    hint: Some(replace_hint(mode).into()),
                });
            }
            final_name = unique_name(&p.name, taken).ok_or("Kein freier Dateiname im Download-Ordner.")?;
        }
        Err("Die Datei liess sich nicht umbenennen.".into())
    }
}

// ---------------------------------------------------------------------------
// Befehle
// ---------------------------------------------------------------------------

/// Neueste Version abfragen (auf Klick oder beim Start, höchstens 1× pro Tag – steuert das Frontend).
#[tauri::command]
pub async fn update_check() -> Result<UpdateInfo, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            let mode = crate::appmode::current()?.mode;
            evaluate(&imp::api_get()?, env!("CARGO_PKG_VERSION"), mode).map(|(i, _)| i)
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    Err("Nur unter Windows verfügbar.".into())
}

/// Neueste Version herunterladen. Keine Argumente: Adresse und Name bestimmt das Backend.
#[tauri::command]
pub async fn update_download(app: tauri::AppHandle) -> Result<DownloadResult, String> {
    #[cfg(windows)]
    {
        use tauri::Emitter;
        tauri::async_runtime::spawn_blocking(move || imp::download(&|p| {
            let _ = app.emit("update-progress", p);
        }))
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("Nur unter Windows verfügbar.".into())
    }
}

#[tauri::command]
pub fn update_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Download-Ordner im Explorer öffnen (fester Known Folder, nichts vom Frontend).
#[tauri::command]
pub fn update_open_folder() -> Result<(), String> {
    #[cfg(windows)]
    {
        let dir = imp::downloads_dir()?;
        crate::desktop::shell_open(&dir.display().to_string()).map_err(|_| "Der Download-Ordner konnte nicht geöffnet werden.".into())
    }
    #[cfg(not(windows))]
    Err("Nur unter Windows verfügbar.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, tag: &str, digest: Option<&str>) -> ApiAsset {
        ApiAsset {
            name: name.into(),
            size: 1234,
            browser_download_url: format!("https://github.com/fralineel-kiesel/sys-conf/releases/download/{tag}/{name}"),
            digest: digest.map(String::from),
        }
    }
    const D: &str = "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

    fn release_json(tag: &str, assets: &[ApiAsset]) -> String {
        let a: Vec<String> = assets
            .iter()
            .map(|a| {
                let d = a.digest.as_ref().map(|d| format!("\"{d}\"")).unwrap_or("null".into());
                format!("{{\"name\":\"{}\",\"size\":{},\"browser_download_url\":\"{}\",\"digest\":{d}}}", a.name, a.size, a.browser_download_url)
            })
            .collect();
        format!("{{\"tag_name\":\"{tag}\",\"html_url\":\"https://github.com/fralineel-kiesel/sys-conf/releases/tag/{tag}\",\"draft\":false,\"prerelease\":false,\"assets\":[{}]}}", a.join(","))
    }

    fn all(tag: &str) -> Vec<ApiAsset> {
        let v = tag.trim_start_matches('v');
        vec![
            asset(&format!("Sys-Conf_{v}_x64-setup.exe"), tag, Some(D)),
            asset(&format!("Sys-Conf_{v}_portable.zip"), tag, Some(D)),
            asset("sys-conf.exe", tag, Some(D)),
        ]
    }

    #[test]
    fn eigene_adresse() {
        assert_eq!(API_URL, format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest"));
        assert!(crate::http::parse_https(API_URL, API_HOSTS).is_ok());
        assert!(crate::http::parse_https(API_URL, DOWNLOAD_HOSTS).is_err(), "API nicht über die Download-Liste");
    }

    #[test]
    fn versionen() {
        assert!(is_newer("v1.0.0", "0.9.0"));
        assert!(is_newer("0.10.0", "0.9.0"), "numerisch, nicht alphabetisch");
        assert!(!is_newer("v0.9.0", "0.9.0"), "gleiche Version ist kein Update");
        assert!(!is_newer("v0.8.0", "0.9.0"), "kein Downgrade");
        assert!(!is_newer("1.0.0-rc.1", "1.0.0"));
        assert!(is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(is_newer("1.0.0-rc.10", "1.0.0-rc.2"));
        assert!(!is_newer("kaputt", "0.9.0"));
        assert!(!is_newer("v1.0", "0.9.0"));
        assert!(!is_newer("v1.0.0.0", "0.9.0"));
        assert!(parse_version("1.0.0-").is_none());
    }

    #[test]
    fn datei_je_modus() {
        let a = all("v1.0.0");
        assert_eq!(pick_asset(&a, InstallMode::Installed).unwrap().name, "Sys-Conf_1.0.0_x64-setup.exe");
        assert_eq!(pick_asset(&a, InstallMode::Portable).unwrap().name, "Sys-Conf_1.0.0_portable.zip");
        assert_eq!(pick_asset(&a, InstallMode::Loose).unwrap().name, "sys-conf.exe");
        assert!(pick_asset(&a[..1], InstallMode::Portable).is_err(), "Datei fehlt");
        let mut two = a.clone();
        two.push(asset("Sys-Conf_1.0.0_arm64-setup.exe", "v1.0.0", Some(D)));
        assert!(pick_asset(&two, InstallMode::Installed).is_err(), "mehrdeutig → nichts");
    }

    #[test]
    fn pruefsumme_und_adresse() {
        let tag = "v1.0.0";
        let ok = check_asset(&asset("sys-conf.exe", tag, Some(D)), tag, "1.0.0").unwrap();
        assert_eq!(ok.sha256, D[7..].to_ascii_lowercase());
        assert_eq!(check_asset(&asset("sys-conf.exe", tag, None), tag, "1.0.0").unwrap_err(), NO_DIGEST, "fehlende Prüfsumme");
        assert!(check_asset(&asset("sys-conf.exe", tag, Some("sha1:abcd")), tag, "1.0.0").is_err(), "anderer Algorithmus");
        assert!(check_asset(&asset("sys-conf.exe", tag, Some("sha256:abc")), tag, "1.0.0").is_err(), "zu kurz");
        // Fremder Host / fremdes Repo / anderer Tag
        for url in [
            "https://evil.example/fralineel-kiesel/sys-conf/releases/download/v1.0.0/sys-conf.exe",
            "https://github.com/someone/sys-conf/releases/download/v1.0.0/sys-conf.exe",
            "https://github.com/fralineel-kiesel/sys-conf/releases/download/v0.1.0/sys-conf.exe",
            "http://github.com/fralineel-kiesel/sys-conf/releases/download/v1.0.0/sys-conf.exe",
        ] {
            let mut a = asset("sys-conf.exe", tag, Some(D));
            a.browser_download_url = url.into();
            assert!(check_asset(&a, tag, "1.0.0").is_err(), "{url} muss abgelehnt werden");
        }
        let mut big = asset("sys-conf.exe", tag, Some(D));
        big.size = MAX_ASSET_BYTES + 1;
        assert!(check_asset(&big, tag, "1.0.0").is_err(), "über 100 MB");
        for bad in ["..\\x.exe", "a/b.exe", ".hidden", "x y.exe", "a..exe"] {
            assert!(!safe_name(bad), "{bad}");
        }
    }

    #[test]
    fn auswerten() {
        let j = release_json("v1.0.0", &all("v1.0.0"));
        let (info, p) = evaluate(&j, "0.9.0", InstallMode::Portable).unwrap();
        assert!(info.newer);
        assert_eq!(info.latest, "1.0.0");
        assert_eq!(p.unwrap().name, "Sys-Conf_1.0.0_portable.zip");
        // Gleich oder älter: nichts zu laden (kein Downgrade)
        let (info, p) = evaluate(&release_json("v0.9.0", &all("v0.9.0")), "0.9.0", InstallMode::Loose).unwrap();
        assert!(!info.newer && p.is_none());
        let (info, p) = evaluate(&release_json("v0.8.0", &all("v0.8.0")), "0.9.0", InstallMode::Loose).unwrap();
        assert!(!info.newer && p.is_none(), "Downgrade nie");
        // Ohne Prüfsumme: Hinweis statt Download
        let (info, p) = evaluate(&release_json("v1.0.0", &[asset("sys-conf.exe", "v1.0.0", None)]), "0.9.0", InstallMode::Loose).unwrap();
        assert!(p.is_none());
        assert_eq!(info.problem.as_deref(), Some(NO_DIGEST));
        // Fremde Release-Seite im JSON → eigene Standardseite
        let j = j.replace("https://github.com/fralineel-kiesel/sys-conf/releases/tag/v1.0.0", "https://evil.example/x");
        assert_eq!(evaluate(&j, "0.9.0", InstallMode::Loose).unwrap().0.release_url, "https://github.com/fralineel-kiesel/sys-conf/releases/latest");
        assert!(evaluate("{}", "0.9.0", InstallMode::Loose).is_err());
        assert!(evaluate(&release_json("v1.0.0", &[]).replace("\"draft\":false", "\"draft\":true"), "0.9.0", InstallMode::Loose).is_err());
    }

    #[test]
    fn fehlertexte() {
        assert_eq!(api_error_text(Some(404), ""), NO_RELEASE);
        assert_eq!(api_error_text(Some(403), ""), RATE_LIMIT);
        assert_eq!(api_error_text(None, "Keine Verbindung zum Server."), "Keine Verbindung zum Server.");
    }

    #[test]
    fn nie_ueberschreiben() {
        let existing = ["sys-conf.exe", "sys-conf (1).exe", "x.zip.part"];
        let taken = |n: &str| existing.contains(&n) || existing.contains(&format!("{n}.part").as_str());
        assert_eq!(unique_name("sys-conf.exe", taken).unwrap(), "sys-conf (2).exe");
        assert_eq!(unique_name("x.zip", taken).unwrap(), "x (1).zip", "auch eine liegengebliebene .part zählt");
        assert_eq!(unique_name("neu.zip", taken).unwrap(), "neu.zip");
        assert!(unique_name("a.exe", |_| true).is_none(), "nach 99 Versuchen aufgeben");
    }

    #[test]
    fn internet_markierung() {
        let z = zone_identifier("https://github.com/x/y/releases/tag/v1", "https://github.com/x/y/releases/download/v1/a.zip");
        assert!(z.starts_with("[ZoneTransfer]\r\nZoneId=3\r\n"));
        assert!(z.contains("HostUrl=https://github.com/x/y/releases/download/v1/a.zip"));
    }

    #[test]
    fn hinweise_ohne_eszett() {
        for m in [InstallMode::Installed, InstallMode::Portable, InstallMode::Loose] {
            assert!(!replace_hint(m).contains('\u{df}'), "ss statt Eszett");
        }
        assert!(replace_hint(InstallMode::Portable).contains("Sys-Conf-Daten"));
    }
}
