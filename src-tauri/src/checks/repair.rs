//! Reparaturen im Modul Checks (Etappe 7, Sicherheitsregel 22) – genau drei, sonst nichts:
//!
//! * **A) Temp-Dateien** (beim Befund „Freier Platz“): nur `%TEMP%` des aktuellen Kontos, mit
//!   Adminrechten zusätzlich `<Windows>\Temp`. Nur Dateien älter als 7 Tage, keine Links/Junctions
//!   verfolgen (und nicht löschen), gesperrte Dateien überspringen. Papierkorb nur mit eigenem
//!   Häkchen über die Shell-API (`SHEmptyRecycleBinW`).
//! * **B) Firewall ein** (beim Befund „Firewall“): nur ausgeschaltete Profile der Windows-Firewall,
//!   über die dokumentierte COM-API `INetFwPolicy2`, braucht Adminrechte. Es gibt **keinen Codepfad
//!   zum Ausschalten** (`enable_profile` kennt nur `VARIANT_TRUE`). Fremd-Firewall aktiv oder per
//!   Richtlinie verwaltet → kein Knopf, nur Erklärung. Nach dem Schreiben zurücklesen.
//! * **C) Systemdateien** (beim Befund „Abstürze“): `Dism.exe /Online /Cleanup-Image /RestoreHealth`,
//!   danach `sfc.exe /scannow` – fester Pfad in System32, feste Argumente, keine Shell, kein Fenster,
//!   braucht Adminrechte. **Nie hart abbrechen** (kein Kill, kein Zeitlimit): „Abbrechen“ wirkt nur
//!   zwischen DISM und SFC. Ergebnis nur so genau, wie es die Exit-Codes erlauben.
//!
//! Alles nur auf Klick mit Bestätigung (Sheet im Frontend), nie während einer Prüfung. Jede
//! ausgeführte Reparatur kommt ins Protokoll (`setup-log.json`, Schrittart „Reparatur“).
//! Planen und Bewerten sind reine Funktionen (getestet), die Windows-Schicht ist dünn.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

// ---------------------------------------------------------------------------
// Gemeinsam
// ---------------------------------------------------------------------------

/// Die drei Reparaturen. Andere gibt es nicht.
// Die Zuordnung ist die Quelle für repairutil.ts (Test vergleicht); das Backend selbst braucht sie nicht.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RepairId {
    Temp,
    Firewall,
    Sysfiles,
}

/// Welcher Befund bietet welche Reparatur an (gespiegelt in `repairutil.ts`, Test vergleicht).
#[allow(dead_code)]
pub const FOR_FINDING: &[(&str, RepairId)] = &[("free-space", RepairId::Temp), ("firewall", RepairId::Firewall), ("crashes", RepairId::Sysfiles)];

#[allow(dead_code)]
pub fn repair_for_finding(id: &str) -> Option<RepairId> {
    FOR_FINDING.iter().find(|(f, _)| *f == id).map(|(_, r)| *r)
}

/// Nur eine Reparatur gleichzeitig.
static BUSY: AtomicBool = AtomicBool::new(false);
/// DISM/SFC läuft (für die Warnung beim Schliessen)
static SYSFILES_RUNNING: AtomicBool = AtomicBool::new(false);
static SYSFILES_CANCEL: AtomicBool = AtomicBool::new(false);

struct BusyGuard;
impl BusyGuard {
    fn take() -> Result<BusyGuard, String> {
        if BUSY.swap(true, Ordering::SeqCst) {
            return Err("Es läuft schon eine Reparatur.".into());
        }
        Ok(BusyGuard)
    }
}
impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Läuft gerade DISM oder SFC? (lib.rs warnt dann beim Schliessen)
pub fn sysfiles_running() -> bool {
    SYSFILES_RUNNING.load(Ordering::SeqCst)
}

/// Protokolleintrag (Fehler beim Schreiben werden nur übergangen – wie in Einrichten).
#[cfg_attr(not(windows), allow(dead_code))]
fn log(label: &str, id: &str, result: crate::setup::RowResult, reason: &str) {
    let (Some(owner), Ok(dir)) = (crate::perf::snapshot::this_owner(), crate::paths::data_dir()) else { return };
    let e = crate::setup::log::entry(&owner, super::fmt::now_unix(), crate::setup::StepKind::Reparatur, label, id, result, reason);
    let _ = crate::setup::log::append(&dir, vec![e]);
}

// ---------------------------------------------------------------------------
// A) Temp-Dateien
// ---------------------------------------------------------------------------

/// Nur Dateien, die mindestens so alt sind (Erstellt UND Geändert).
pub const MIN_AGE_DAYS: u64 = 7;
pub const MIN_AGE_SECS: u64 = MIN_AGE_DAYS * 24 * 3600;
/// Schutz vor riesigen Bäumen: so viele Einträge höchstens ansehen, so tief höchstens gehen.
pub const MAX_ENTRIES: usize = 300_000;
pub const MAX_DEPTH: usize = 32;

/// Ist das ein erlaubter Temp-Ordner? Absolut, mindestens drei Teile (`C:\…\Temp`), letzter
/// Teil heisst „Temp“. So kann eine verbogene Umgebungsvariable (TEMP=C:\) nie dazu führen,
/// dass Sys-Conf ein Laufwerk oder das Profil aufräumt.
pub fn valid_temp_root(p: &Path) -> bool {
    let s = p.to_string_lossy().replace('/', "\\");
    let s = s.trim_end_matches('\\');
    let parts: Vec<&str> = s.split('\\').filter(|x| !x.is_empty()).collect();
    let absolute = s.len() > 2 && s.as_bytes()[1] == b':' && s.as_bytes()[0].is_ascii_alphabetic();
    absolute && !s.starts_with("\\\\") && parts.len() >= 3 && parts.last().is_some_and(|l| l.eq_ignore_ascii_case("Temp")) && !parts.contains(&"..")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempRoot {
    /// "user" | "system"
    pub id: &'static str,
    pub label: String,
    pub path: PathBuf,
}

/// Feste Wurzeln: `%TEMP%` des Kontos, mit Adminrechten zusätzlich `<Windows>\Temp`.
/// `user_temp` = Temp-Ordner des Prozesses, `windows_dir` = Windows-Ordner (aus System32).
pub fn temp_roots(user_temp: Option<&Path>, windows_dir: Option<&Path>, admin: bool, account: &str) -> Vec<TempRoot> {
    let mut out = Vec::new();
    if let Some(u) = user_temp.filter(|p| valid_temp_root(p)) {
        let label = if account.is_empty() { "Temp-Ordner des Kontos".to_string() } else { format!("Temp-Ordner des Kontos {account}") };
        out.push(TempRoot { id: "user", label, path: u.to_path_buf() });
    }
    if admin {
        if let Some(w) = windows_dir.map(|w| w.join("Temp")).filter(|p| valid_temp_root(p)) {
            // Nicht doppelt (z. B. wenn TEMP auf C:\Windows\Temp zeigt)
            if !out.iter().any(|r| crate::uninstall::is_inside(&r.path, &w) && crate::uninstall::is_inside(&w, &r.path)) {
                out.push(TempRoot { id: "system", label: "Temp-Ordner von Windows".into(), path: w });
            }
        }
    }
    out
}

/// Darf diese Datei weg? Keine Links, keine Ordner, alt genug (jüngere Zeit von Erstellt/Geändert).
pub fn file_eligible(is_link: bool, is_dir: bool, age_secs: Option<u64>) -> bool {
    !is_link && !is_dir && age_secs.is_some_and(|a| a >= MIN_AGE_SECS)
}

/// Alter = Zeit seit dem JÜNGEREN der beiden Zeitpunkte (konservativ). None = unbekannt → bleibt.
fn age_secs(m: &std::fs::Metadata, now: std::time::SystemTime) -> Option<u64> {
    let newest = match (m.modified().ok(), m.created().ok()) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return None,
    };
    now.duration_since(newest).ok().map(|d| d.as_secs())
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempCount {
    pub files: u64,
    pub bytes: u64,
    /// Zu viele Einträge – nicht alles angesehen
    pub truncated: bool,
}

/// Baum durchgehen, ohne Links zu folgen. `on_file` bekommt nur Dateien, die `file_eligible` erfüllen;
/// `on_dir_done` bekommt jeden Unterordner (nach seinem Inhalt), nie die Wurzel.
fn walk(root: &Path, on_file: &mut dyn FnMut(&Path, u64), on_dir_done: &mut dyn FnMut(&Path, Option<u64>)) -> bool {
    let now = std::time::SystemTime::now();
    let mut seen = 0usize;
    fn rec(dir: &Path, depth: usize, now: std::time::SystemTime, seen: &mut usize, on_file: &mut dyn FnMut(&Path, u64), on_dir_done: &mut dyn FnMut(&Path, Option<u64>)) -> bool {
        let Ok(rd) = std::fs::read_dir(dir) else { return true };
        for e in rd.flatten() {
            *seen += 1;
            if *seen > MAX_ENTRIES {
                return false;
            }
            let p = e.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            if crate::uninstall::is_link(&m) {
                continue; // weder folgen noch löschen
            }
            if m.is_dir() {
                if depth < MAX_DEPTH {
                    if !rec(&p, depth + 1, now, seen, on_file, on_dir_done) {
                        return false;
                    }
                    let created = m.created().ok().and_then(|c| now.duration_since(c).ok()).map(|d| d.as_secs());
                    on_dir_done(&p, created);
                }
            } else if file_eligible(false, false, age_secs(&m, now)) {
                on_file(&p, m.len());
            }
        }
        true
    }
    rec(root, 0, now, &mut seen, on_file, on_dir_done)
}

/// Zählen (Vorschau).
pub fn count_temp(root: &Path) -> TempCount {
    let mut c = TempCount::default();
    let complete = walk(
        root,
        &mut |_, len| {
            c.files += 1;
            c.bytes += len;
        },
        &mut |_, _| {},
    );
    c.truncated = !complete;
    c
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempDeleted {
    pub files: u64,
    pub bytes: u64,
    /// gesperrt oder schreibgeschützt – übersprungen
    pub skipped: u64,
}

/// Löschen nach derselben Regel. Leere Unterordner, die selbst älter als 7 Tage sind, werden
/// entfernt (`remove_dir` scheitert bei nicht leeren Ordnern – das ist gewollt). Die Wurzel bleibt.
pub fn delete_temp(root: &Path) -> TempDeleted {
    if !valid_temp_root(root) {
        return TempDeleted::default();
    }
    let mut d = TempDeleted::default();
    walk(
        root,
        &mut |p, len| {
            // unmittelbar vor dem Löschen noch einmal: kein Link (falls inzwischen ersetzt)
            let ok = std::fs::symlink_metadata(p).map(|m| !crate::uninstall::is_link(&m) && m.is_file()).unwrap_or(false) && std::fs::remove_file(p).is_ok();
            if ok {
                d.files += 1;
                d.bytes += len;
            } else {
                d.skipped += 1;
            }
        },
        &mut |p, created| {
            if created.is_some_and(|a| a >= MIN_AGE_SECS) {
                let _ = std::fs::remove_dir(p);
            }
        },
    );
    d
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempRootView {
    pub id: &'static str,
    pub label: String,
    pub path: String,
    pub count: TempCount,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecycleInfo {
    pub bytes: u64,
    pub items: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempPreview {
    pub roots: Vec<TempRootView>,
    pub recycle: Option<RecycleInfo>,
    pub account: String,
    pub other_account: Option<bool>,
    pub admin: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempResult {
    pub deleted: TempDeleted,
    /// Papierkorb geleert? (None = nicht gewählt)
    pub recycle: Option<Result<u64, String>>,
    pub message: String,
}

/// Ergebnistext (rein).
pub fn temp_message(d: &TempDeleted, recycle: Option<&Result<u64, String>>) -> String {
    let mut s = if d.files == 0 { "Keine alten Temp-Dateien gelöscht.".to_string() } else { format!("{} Dateien gelöscht ({}).", super::fmt::num(d.files as f64, 0), fmt_bytes(d.bytes)) };
    if d.skipped > 0 {
        s.push_str(&format!(" {} übersprungen (in Gebrauch oder geschützt).", super::fmt::num(d.skipped as f64, 0)));
    }
    match recycle {
        Some(Ok(b)) => s.push_str(&format!(" Papierkorb geleert ({}).", fmt_bytes(*b))),
        Some(Err(e)) => s.push_str(&format!(" Papierkorb nicht geleert: {e}")),
        None => {}
    }
    s
}

/// 1'234.5 MB (de-CH, wie im Frontend)
pub fn fmt_bytes(b: u64) -> String {
    let b = b as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{} GB", super::fmt::num(b / 1024f64.powi(3), 1))
    } else if b >= 1024.0 * 1024.0 {
        format!("{} MB", super::fmt::num(b / 1024f64.powi(2), 1))
    } else {
        format!("{} KB", super::fmt::num((b / 1024.0).ceil(), 0))
    }
}

// ---------------------------------------------------------------------------
// B) Firewall (nur einschalten)
// ---------------------------------------------------------------------------

/// Profile der Windows-Firewall (NET_FW_PROFILE_TYPE2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FwProfile {
    Domain,
    Private,
    Public,
}

impl FwProfile {
    pub const ALL: [FwProfile; 3] = [FwProfile::Domain, FwProfile::Private, FwProfile::Public];
    /// NET_FW_PROFILE2_DOMAIN = 1, PRIVATE = 2, PUBLIC = 4
    pub fn bits(self) -> i32 {
        match self {
            FwProfile::Domain => 1,
            FwProfile::Private => 2,
            FwProfile::Public => 4,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            FwProfile::Domain => "Domänennetzwerk",
            FwProfile::Private => "Privates Netzwerk",
            FwProfile::Public => "Öffentliches Netzwerk",
        }
    }
}

/// NET_FW_MODIFY_STATE_GP_OVERRIDE: Gruppenrichtlinie überschreibt lokale Einstellungen.
pub const MODIFY_GP_OVERRIDE: i32 = 1;

/// Was Windows liefert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FwState {
    /// je Profil: an/aus (None = nicht lesbar)
    pub enabled: Vec<(FwProfile, Option<bool>)>,
    /// LocalPolicyModifyState (None = nicht lesbar)
    pub modify_state: Option<i32>,
    /// eingeschaltete Fremd-Firewalls laut Sicherheitscenter
    pub third_party: Vec<String>,
    pub admin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FwProfileView {
    pub profile: FwProfile,
    pub label: &'static str,
    /// "on" | "off" | "unknown"
    pub state: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FwPlan {
    /// Knopf anbieten?
    pub offer: bool,
    /// Diese Profile würden eingeschaltet (nur ausgeschaltete)
    pub enable: Vec<FwProfile>,
    /// Warum kein Knopf (Fremd-Firewall, Richtlinie, nichts zu tun, nicht lesbar)
    pub reason: Option<String>,
    pub needs_admin: bool,
    pub profiles: Vec<FwProfileView>,
}

/// Rein: Was würde die Reparatur tun? Nie „ausschalten“ – die Liste enthält nur Profile zum Einschalten.
pub fn plan_firewall(s: &FwState) -> FwPlan {
    let profiles = s
        .enabled
        .iter()
        .map(|(p, e)| FwProfileView { profile: *p, label: p.label(), state: match e { Some(true) => "on", Some(false) => "off", None => "unknown" } })
        .collect();
    let enable: Vec<FwProfile> = s.enabled.iter().filter(|(_, e)| *e == Some(false)).map(|(p, _)| *p).collect();
    let no = |reason: String| FwPlan { offer: false, enable: Vec::new(), reason: Some(reason), needs_admin: false, profiles: Vec::new() };
    let mut plan = if !s.third_party.is_empty() {
        no(format!(
            "Eine andere Firewall ist eingeschaltet ({}). Sys-Conf schaltet die Windows-Firewall dann nicht ein – zwei Firewalls können sich stören. Die andere Firewall in ihrem eigenen Programm prüfen.",
            s.third_party.join(", ")
        ))
    } else if s.modify_state == Some(MODIFY_GP_OVERRIDE) {
        no("Die Firewall wird per Richtlinie verwaltet (z. B. von der Firma). Sys-Conf ändert daran nichts – bitte die IT fragen.".into())
    } else if enable.is_empty() && s.enabled.iter().all(|(_, e)| e.is_some()) {
        no("Die Windows-Firewall ist für alle Netzwerke eingeschaltet – nichts zu tun.".into())
    } else if enable.is_empty() {
        no("Windows meldet den Zustand der Firewall nicht vollständig – Sys-Conf ändert darum nichts.".into())
    } else {
        FwPlan { offer: true, enable, reason: None, needs_admin: !s.admin, profiles: Vec::new() }
    };
    plan.profiles = profiles;
    plan
}

/// Ist ein Produkt aus dem Sicherheitscenter die Windows-Firewall selbst? (Heuristik über den
/// Namen – siehe „ungeprüft“ im PR: wie Windows seine eigene Firewall dort benennt, ist nicht belegt.)
pub fn is_windows_firewall(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("windows") || n.contains("microsoft") || n.contains("defender")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FwRow {
    pub label: &'static str,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FwResult {
    pub rows: Vec<FwRow>,
    pub message: String,
}

// ---------------------------------------------------------------------------
// C) Systemdateien (DISM, dann SFC)
// ---------------------------------------------------------------------------

/// Feste Programme (in System32) und feste Argumente – nichts davon kommt vom Frontend.
pub const DISM_EXE: &str = "Dism.exe";
pub const DISM_ARGS: &[&str] = &["/Online", "/Cleanup-Image", "/RestoreHealth"];
pub const SFC_EXE: &str = "sfc.exe";
pub const SFC_ARGS: &[&str] = &["/scannow"];

/// CBS_E_SOURCE_MISSING – laut Microsoft Learn („Configure a Windows Repair Source“): Quelldateien nicht gefunden.
pub const DISM_SOURCE_MISSING: u32 = 0x800F_081F;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolResult {
    /// "ok" | "done" (abgeschlossen, Ergebnis in der Ausgabe) | "failed"
    pub kind: &'static str,
    pub code: u32,
    pub message: String,
}

/// DISM: nur 0 ist sicher „erfolgreich“; 0x800F081F ist dokumentiert. Alles andere: Code + Log.
pub fn dism_result(code: u32) -> ToolResult {
    match code {
        0 => ToolResult { kind: "ok", code, message: "DISM: Der Komponentenspeicher wurde geprüft und, falls nötig, repariert.".into() },
        DISM_SOURCE_MISSING => ToolResult {
            kind: "failed",
            code,
            message: "DISM: Die Quelldateien wurden nicht gefunden (0x800F081F). Meist fehlt die Internetverbindung, oder Windows Update ist gesperrt (z. B. von der Firma).".into(),
        },
        _ => ToolResult { kind: "failed", code, message: format!("DISM: Abgeschlossen mit Code 0x{code:08X} – Details in der Ausgabe bzw. in %SystemRoot%\\Logs\\DISM\\dism.log.") },
    }
}

/// SFC: Die Exit-Codes sind nicht dokumentiert – darum nie „alles gut“ behaupten.
pub fn sfc_result(code: u32) -> ToolResult {
    ToolResult { kind: "done", code, message: format!("SFC: Abgeschlossen (Code {code}). Das Ergebnis steht in der Ausgabe; Details in %SystemRoot%\\Logs\\CBS\\CBS.log.") }
}

/// Ausgabe dekodieren: sfc schreibt (ungeprüft) UTF-16LE, wenn die Ausgabe umgeleitet ist; DISM
/// die OEM-Codepage. Erkennung: viele Nullbytes an ungeraden Stellen = UTF-16LE.
pub fn looks_utf16le(bytes: &[u8]) -> bool {
    let n = bytes.len() / 2;
    if n < 4 {
        return false;
    }
    let zeros = bytes.chunks_exact(2).filter(|c| c[1] == 0).count();
    zeros * 10 >= n * 6
}

pub fn decode_utf16le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&units).replace('\u{feff}', "")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SysfilesResult {
    pub dism: Option<ToolResult>,
    pub sfc: Option<ToolResult>,
    /// zwischen DISM und SFC abgebrochen
    pub cancelled: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputChunk {
    /// "dism" | "sfc"
    pub phase: &'static str,
    pub text: String,
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::setup::RowResult;

    pub fn system_dir() -> Result<PathBuf, String> {
        use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
        let mut buf = [0u16; 260];
        // SAFETY: buf hat die angegebene Länge.
        let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n >= buf.len() {
            return Err("Systemordner nicht gefunden.".into());
        }
        Ok(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
    }

    // ---- A: Temp -------------------------------------------------------------------------

    fn roots() -> (Vec<TempRoot>, crate::system::Accounts, bool) {
        let acc = crate::system::accounts();
        let admin = crate::system::is_admin();
        let user_temp = std::env::temp_dir();
        let windows = system_dir().ok().and_then(|s| s.parent().map(Path::to_path_buf));
        (temp_roots(Some(&user_temp), windows.as_deref(), admin, &acc.user), acc, admin)
    }

    pub fn recycle_info() -> Option<RecycleInfo> {
        use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
        let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
        // SAFETY: Null = alle Laufwerke; info hat die richtige Grösse.
        let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
        (hr >= 0).then(|| RecycleInfo { bytes: info.i64Size.max(0) as u64, items: info.i64NumItems.max(0) as u64 })
    }

    fn empty_recycle() -> Result<u64, String> {
        use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND};
        let before = recycle_info().map(|r| r.bytes).unwrap_or(0);
        // SAFETY: kein Fenster, alle Laufwerke, keine Rückfrage (die Bestätigung war im Sheet).
        let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
        // S_OK; leerer Papierkorb liefert je nach Windows einen Fehlercode → nur melden, wenn etwas drin war
        if hr >= 0 || before == 0 {
            Ok(before)
        } else {
            Err(format!("Windows meldet Fehler 0x{:08X}.", hr as u32))
        }
    }

    pub fn temp_scan() -> TempPreview {
        let (roots, acc, admin) = roots();
        let roots = roots.into_iter().map(|r| TempRootView { id: r.id, label: r.label, path: r.path.display().to_string(), count: count_temp(&r.path) }).collect();
        TempPreview { roots, recycle: recycle_info(), other_account: acc.other(), account: acc.user, admin }
    }

    pub fn temp_run(recycle: bool) -> Result<TempResult, String> {
        let _busy = BusyGuard::take()?;
        let (roots, _, _) = roots();
        let mut d = TempDeleted::default();
        for r in &roots {
            let x = delete_temp(&r.path);
            d.files += x.files;
            d.bytes += x.bytes;
            d.skipped += x.skipped;
        }
        let rb = recycle.then(empty_recycle);
        let message = temp_message(&d, rb.as_ref());
        log("Temp-Dateien löschen", "repair-temp", if d.files > 0 || d.skipped == 0 { RowResult::Done } else { RowResult::Failed }, &message);
        Ok(TempResult { deleted: d, recycle: rb, message })
    }

    // ---- B: Firewall ---------------------------------------------------------------------

    struct Com(bool);
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: gehört zum erfolgreichen CoInitializeEx in diesem Thread.
                unsafe { windows::Win32::System::Com::CoUninitialize() };
            }
        }
    }
    fn com() -> Com {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        // SAFETY: einfacher Aufruf.
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }

    fn policy() -> Result<windows::Win32::NetworkManagement::WindowsFirewall::INetFwPolicy2, String> {
        use windows::Win32::NetworkManagement::WindowsFirewall::NetFwPolicy2;
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
        // SAFETY: dokumentierte COM-Klasse HNetCfg.FwPolicy2.
        unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }.map_err(|e| format!("Die Windows-Firewall ist nicht erreichbar (0x{:08X}).", e.code().0 as u32))
    }

    fn read_enabled(p: &windows::Win32::NetworkManagement::WindowsFirewall::INetFwPolicy2, profile: FwProfile) -> Option<bool> {
        use windows::Win32::NetworkManagement::WindowsFirewall::NET_FW_PROFILE_TYPE2;
        // SAFETY: Lesen eines Profils.
        unsafe { p.get_FirewallEnabled(NET_FW_PROFILE_TYPE2(profile.bits())) }.ok().map(|v| v.as_bool())
    }

    /// EINZIGE Schreibstelle: schaltet ein Profil EIN. Einen Wert nimmt die Funktion nicht an.
    fn enable_profile(p: &windows::Win32::NetworkManagement::WindowsFirewall::INetFwPolicy2, profile: FwProfile) -> Result<(), String> {
        use windows::Win32::Foundation::VARIANT_TRUE;
        use windows::Win32::NetworkManagement::WindowsFirewall::NET_FW_PROFILE_TYPE2;
        // SAFETY: dokumentierte Eigenschaft FirewallEnabled (Schreiben braucht Adminrechte).
        unsafe { p.put_FirewallEnabled(NET_FW_PROFILE_TYPE2(profile.bits()), VARIANT_TRUE) }.map_err(|e| format!("Windows lehnt ab (0x{:08X}).", e.code().0 as u32))
    }

    fn third_party() -> Vec<String> {
        super::super::security::firewall_products().into_iter().filter(|p| p.state == 0 && !is_windows_firewall(&p.name)).map(|p| p.name).collect()
    }

    fn state(p: &windows::Win32::NetworkManagement::WindowsFirewall::INetFwPolicy2) -> FwState {
        FwState {
            enabled: FwProfile::ALL.iter().map(|&pr| (pr, read_enabled(p, pr))).collect(),
            // SAFETY: Lesen.
            modify_state: unsafe { p.LocalPolicyModifyState() }.ok().map(|s| s.0),
            third_party: third_party(),
            admin: crate::system::is_admin(),
        }
    }

    pub fn firewall_preview() -> Result<FwPlan, String> {
        let _com = com();
        let p = policy()?;
        Ok(plan_firewall(&state(&p)))
    }

    pub fn firewall_run() -> Result<FwResult, String> {
        let _busy = BusyGuard::take()?;
        if !crate::system::is_admin() {
            return Err("Die Firewall lässt sich nur mit Adminrechten einschalten.".into());
        }
        let _com = com();
        let p = policy()?;
        // Frisch planen – nie eine Liste vom Frontend übernehmen
        let plan = plan_firewall(&state(&p));
        if !plan.offer {
            return Err(plan.reason.unwrap_or_else(|| "Nichts zu tun.".into()));
        }
        let mut rows = Vec::new();
        for pr in plan.enable {
            let row = match enable_profile(&p, pr) {
                Err(e) => FwRow { label: pr.label(), ok: false, detail: e },
                // Zurücklesen: erst dann gilt es als eingeschaltet
                Ok(()) => match read_enabled(&p, pr) {
                    Some(true) => FwRow { label: pr.label(), ok: true, detail: "eingeschaltet".into() },
                    _ => FwRow { label: pr.label(), ok: false, detail: "nicht angewendet – Windows meldet weiterhin „aus“ (vermutlich Richtlinie oder anderer Schutz)".into() },
                },
            };
            log(&format!("Firewall einschalten: {}", pr.label()), "repair-firewall", if row.ok { RowResult::Done } else { RowResult::Failed }, &row.detail);
            rows.push(row);
        }
        let ok = rows.iter().filter(|r| r.ok).count();
        let message = if ok == rows.len() { "Die Windows-Firewall ist jetzt für alle Netzwerke eingeschaltet.".to_string() } else { format!("{ok} von {} Profilen eingeschaltet.", rows.len()) };
        Ok(FwResult { rows, message })
    }

    // ---- C: DISM / SFC -------------------------------------------------------------------

    /// Ein Programm starten und warten – OHNE Zeitlimit und ohne Kill (Regel: nie hart abbrechen).
    fn run_tool(exe: &Path, args: &[&str], phase: &'static str, emit: &(dyn Fn(OutputChunk) + Sync)) -> Result<u32, String> {
        use std::io::Read;
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut child = std::process::Command::new(exe)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("{} liess sich nicht starten: {e}", exe.display()))?;
        let mut err = child.stderr.take();
        // stderr in einem eigenen Thread leeren (sonst kann der Puffer volllaufen)
        let err_thread = std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(e) = err.as_mut() {
                let _ = e.take(64 * 1024).read_to_end(&mut b);
            }
            b
        });
        let mut out = child.stdout.take().ok_or("Keine Ausgabe.")?;
        let mut buf = [0u8; 4096];
        let mut pending: Vec<u8> = Vec::new();
        let mut utf16: Option<bool> = None;
        loop {
            let n = match out.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pending.extend_from_slice(&buf[..n]);
            if utf16.is_none() && pending.len() >= 16 {
                utf16 = Some(looks_utf16le(&pending));
            }
            match utf16 {
                Some(true) => {
                    let even = pending.len() & !1;
                    let text = decode_utf16le(&pending[..even]);
                    pending.drain(..even);
                    emit(OutputChunk { phase, text });
                }
                Some(false) => {
                    // OEM-Codepage: an der letzten Zeilengrenze schneiden (keine halben Zeichen)
                    if let Some(cut) = pending.iter().rposition(|&b| b == b'\n' || b == b'\r') {
                        let text = crate::runner::decode_console_bytes(&pending[..=cut]);
                        pending.drain(..=cut);
                        emit(OutputChunk { phase, text });
                    }
                }
                None => {}
            }
        }
        if !pending.is_empty() {
            let text = if utf16 == Some(true) || looks_utf16le(&pending) { decode_utf16le(&pending) } else { crate::runner::decode_console_bytes(&pending) };
            emit(OutputChunk { phase, text });
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        let err_bytes = err_thread.join().unwrap_or_default();
        if !err_bytes.is_empty() {
            let text = if looks_utf16le(&err_bytes) { decode_utf16le(&err_bytes) } else { crate::runner::decode_console_bytes(&err_bytes) };
            emit(OutputChunk { phase, text });
        }
        Ok(status.code().map(|c| c as u32).unwrap_or(u32::MAX))
    }

    pub fn sysfiles_run(emit: &(dyn Fn(OutputChunk) + Sync)) -> Result<SysfilesResult, String> {
        let _busy = BusyGuard::take()?;
        if !crate::system::is_admin() {
            return Err("DISM und SFC brauchen Adminrechte.".into());
        }
        let sys = system_dir()?;
        SYSFILES_CANCEL.store(false, Ordering::SeqCst);
        SYSFILES_RUNNING.store(true, Ordering::SeqCst);
        struct Running;
        impl Drop for Running {
            fn drop(&mut self) {
                SYSFILES_RUNNING.store(false, Ordering::SeqCst);
            }
        }
        let _running = Running;
        let dism = dism_result(run_tool(&sys.join(DISM_EXE), DISM_ARGS, "dism", emit)?);
        log("Systemdateien: DISM", "repair-dism", if dism.kind == "ok" { RowResult::Done } else { RowResult::Failed }, &dism.message);
        if SYSFILES_CANCEL.load(Ordering::SeqCst) {
            return Ok(SysfilesResult { message: "Nach DISM abgebrochen – SFC wurde nicht gestartet.".into(), dism: Some(dism), sfc: None, cancelled: true });
        }
        let sfc = sfc_result(run_tool(&sys.join(SFC_EXE), SFC_ARGS, "sfc", emit)?);
        log("Systemdateien: SFC", "repair-sfc", RowResult::Done, &sfc.message);
        Ok(SysfilesResult { message: "DISM und SFC sind abgeschlossen. Ein Neustart schadet nicht, wenn Dateien ersetzt wurden.".into(), dism: Some(dism), sfc: Some(sfc), cancelled: false })
    }
}

// ---------------------------------------------------------------------------
// Tauri-Commands – das Frontend schickt höchstens Häkchen, nie Pfade oder Argumente
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn repair_temp_scan() -> Result<TempPreview, String> {
    #[cfg(windows)]
    {
        crate::blocking(|| Ok(imp::temp_scan())).await
    }
    #[cfg(not(windows))]
    Err("Nur unter Windows verfügbar.".into())
}

/// `ack` = Pflicht-Häkchen „Wird endgültig gelöscht“; `recycle` = eigenes Häkchen Papierkorb.
#[tauri::command]
pub async fn repair_temp_run(ack: bool, recycle: bool) -> Result<TempResult, String> {
    if !ack {
        return Err("Bitte zuerst bestätigen, dass die Dateien endgültig gelöscht werden.".into());
    }
    #[cfg(windows)]
    {
        crate::blocking(move || imp::temp_run(recycle)).await
    }
    #[cfg(not(windows))]
    {
        let _ = recycle;
        Err("Nur unter Windows verfügbar.".into())
    }
}

#[tauri::command]
pub async fn repair_firewall_preview() -> Result<FwPlan, String> {
    #[cfg(windows)]
    {
        crate::blocking(imp::firewall_preview).await
    }
    #[cfg(not(windows))]
    Err("Nur unter Windows verfügbar.".into())
}

/// Keine Argumente: Was eingeschaltet wird, plant das Backend frisch.
#[tauri::command]
pub async fn repair_firewall_run() -> Result<FwResult, String> {
    #[cfg(windows)]
    {
        crate::blocking(imp::firewall_run).await
    }
    #[cfg(not(windows))]
    Err("Nur unter Windows verfügbar.".into())
}

#[tauri::command]
pub async fn repair_sysfiles_run(app: tauri::AppHandle) -> Result<SysfilesResult, String> {
    #[cfg(windows)]
    {
        use tauri::Emitter;
        crate::blocking(move || imp::sysfiles_run(&move |c| drop(app.emit("repair-output", c)))).await
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("Nur unter Windows verfügbar.".into())
    }
}

/// Wirkt erst nach DISM (vor SFC). Ein laufendes Programm wird nie beendet.
#[tauri::command]
pub fn repair_sysfiles_cancel() {
    SYSFILES_CANCEL.store(true, Ordering::SeqCst);
}

/// Nach der Warnung trotzdem beenden (DISM/SFC laufen unsichtbar zu Ende).
#[tauri::command]
pub fn repair_quit(app: tauri::AppHandle) {
    QUIT_ANYWAY.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// Benutzer hat die Warnung bestätigt
pub static QUIT_ANYWAY: AtomicBool = AtomicBool::new(false);

/// Beim Schliessen warnen? (lib.rs / Tray „Beenden“)
pub fn should_warn_on_close() -> bool {
    sysfiles_running() && !QUIT_ANYWAY.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_drei_reparaturen() {
        assert_eq!(FOR_FINDING.len(), 3);
        assert_eq!(repair_for_finding("free-space"), Some(RepairId::Temp));
        assert_eq!(repair_for_finding("firewall"), Some(RepairId::Firewall));
        assert_eq!(repair_for_finding("crashes"), Some(RepairId::Sysfiles));
        assert_eq!(repair_for_finding("antivirus"), None);
        // die Befund-IDs gibt es wirklich
        for (id, _) in FOR_FINDING {
            assert!(super::super::JOBS.iter().any(|j| j.id == *id), "{id}");
        }
    }

    #[test]
    fn temp_wurzeln() {
        assert!(valid_temp_root(Path::new(r"C:\Users\a\AppData\Local\Temp")));
        assert!(valid_temp_root(Path::new(r"C:\Windows\Temp\")));
        for bad in [r"C:\", r"C:\Temp", r"C:\Users\a", r"C:\Windows", r"\\server\share\Temp", r"Temp", r"C:\Users\..\Temp", r"D:\Daten\Temporär"] {
            assert!(!valid_temp_root(Path::new(bad)), "{bad}");
        }
        let user = PathBuf::from(r"C:\Users\a\AppData\Local\Temp");
        let win = PathBuf::from(r"C:\Windows");
        let r = temp_roots(Some(&user), Some(&win), false, "PC\\a");
        assert_eq!(r.len(), 1, "ohne Admin nur der eigene Temp-Ordner");
        assert!(r[0].label.contains("PC\\a"), "wessen Temp-Ordner");
        let r = temp_roots(Some(&user), Some(&win), true, "");
        assert_eq!(r.iter().map(|x| x.id).collect::<Vec<_>>(), ["user", "system"]);
        assert!(r[1].path.ends_with("Temp"));
        // verbogenes TEMP wird nicht genommen
        assert!(temp_roots(Some(Path::new(r"C:\")), None, false, "").is_empty());
    }

    #[test]
    fn temp_regel() {
        let d = 24 * 3600;
        assert!(file_eligible(false, false, Some(7 * d)));
        assert!(!file_eligible(false, false, Some(7 * d - 1)), "jünger als 7 Tage bleibt");
        assert!(!file_eligible(false, false, None), "Alter unbekannt bleibt");
        assert!(!file_eligible(true, false, Some(100 * d)), "Link bleibt");
        assert!(!file_eligible(false, true, Some(100 * d)), "Ordner nie als Datei");
    }

    #[test]
    fn temp_loeschen_echt() {
        // In einem Test-Ordner, der „Temp“ heisst: frische Dateien bleiben, Links werden nicht verfolgt
        let base = std::env::temp_dir().join(format!("sysconf-repair-{}", std::process::id()));
        let root = base.join("x").join("Temp");
        let outside = base.join("draussen");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("neu.tmp"), b"1").unwrap();
        std::fs::write(outside.join("wichtig.txt"), b"2").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let c = count_temp(&root);
        assert_eq!(c.files, 0, "frische Dateien zählen nicht");
        let r = delete_temp(&root);
        assert_eq!(r.files, 0);
        assert!(root.join("neu.tmp").exists());
        assert!(outside.join("wichtig.txt").exists());
        // Wurzel mit falschem Namen: nichts
        assert_eq!(delete_temp(&outside), TempDeleted::default());
        let _ = std::fs::remove_dir_all(&base);
    }

    fn fw(dom: Option<bool>, prv: Option<bool>, pub_: Option<bool>) -> FwState {
        FwState { enabled: vec![(FwProfile::Domain, dom), (FwProfile::Private, prv), (FwProfile::Public, pub_)], modify_state: Some(0), third_party: vec![], admin: true }
    }

    #[test]
    fn firewall_plan_nur_einschalten() {
        let p = plan_firewall(&fw(Some(true), Some(false), Some(false)));
        assert!(p.offer);
        assert_eq!(p.enable, [FwProfile::Private, FwProfile::Public], "nur ausgeschaltete Profile");
        let p = plan_firewall(&fw(Some(true), Some(true), Some(true)));
        assert!(!p.offer && p.enable.is_empty(), "alles an → nichts zu tun");
        let p = plan_firewall(&fw(None, None, None));
        assert!(!p.offer, "nicht lesbar → nichts ändern");
        let mut s = fw(Some(false), Some(false), Some(false));
        s.modify_state = Some(MODIFY_GP_OVERRIDE);
        let p = plan_firewall(&s);
        assert!(!p.offer && p.reason.unwrap().contains("Richtlinie"));
        let mut s = fw(Some(false), Some(false), Some(false));
        s.third_party = vec!["Sophos Firewall".into()];
        let p = plan_firewall(&s);
        assert!(!p.offer && p.reason.unwrap().contains("Sophos"));
        let mut s = fw(Some(false), Some(true), Some(true));
        s.admin = false;
        assert!(plan_firewall(&s).needs_admin);
        assert!(is_windows_firewall("Windows Defender Firewall") && !is_windows_firewall("Sophos Firewall"));
    }

    #[test]
    fn firewall_quelltext_kennt_kein_aus() {
        // Regel 22: kein Codepfad zum Ausschalten – geschrieben wird nur VARIANT_TRUE
        let src = include_str!("repair.rs").split("#[cfg(test)]").next().unwrap();
        let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        assert_eq!(code.matches("put_FirewallEnabled(").count(), 1);
        assert!(code.contains("put_FirewallEnabled(NET_FW_PROFILE_TYPE2(profile.bits()), VARIANT_TRUE)"));
        assert!(!code.contains(&["VARIANT", "_FALSE"].concat()));
    }

    #[test]
    fn dism_sfc_fest() {
        assert_eq!(DISM_EXE, "Dism.exe");
        assert_eq!(DISM_ARGS, ["/Online", "/Cleanup-Image", "/RestoreHealth"]);
        assert_eq!(SFC_EXE, "sfc.exe");
        assert_eq!(SFC_ARGS, ["/scannow"]);
        assert_eq!(dism_result(0).kind, "ok");
        assert!(dism_result(DISM_SOURCE_MISSING).message.contains("0x800F081F"));
        assert!(dism_result(5).message.contains("dism.log"));
        // SFC: nie „alles in Ordnung“ aus dem Exit-Code ableiten
        for c in [0, 1, 2, 3] {
            assert_eq!(sfc_result(c).kind, "done");
            assert!(sfc_result(c).message.contains("CBS.log"));
        }
        // kein Kill, kein Zeitlimit
        let src = include_str!("repair.rs").split("#[cfg(test)]").next().unwrap();
        let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        assert!(!code.contains(&[".ki", "ll()"].concat()) && !code.contains(&["Terminate", "Process"].concat()));
    }

    #[test]
    fn ausgabe_dekodieren() {
        let w: Vec<u8> = "Überprüfung 100 %".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert!(looks_utf16le(&w));
        assert_eq!(decode_utf16le(&w), "Überprüfung 100 %");
        assert!(!looks_utf16le(b"Deployment Image Servicing and Management tool"));
    }

    #[test]
    fn texte() {
        let m = temp_message(&TempDeleted { files: 1234, bytes: 5 * 1024 * 1024, skipped: 3 }, Some(&Ok(1024 * 1024 * 1024)));
        assert!(m.contains("1'234 Dateien") && m.contains("5.0 MB") && m.contains("3 übersprungen") && m.contains("1.0 GB"), "{m}");
        for t in [m, dism_result(1).message, sfc_result(0).message, plan_firewall(&fw(Some(true), Some(true), Some(true))).reason.unwrap()] {
            assert!(!t.contains('\u{df}'), "„ss“ statt Eszett: {t}");
        }
    }
}
