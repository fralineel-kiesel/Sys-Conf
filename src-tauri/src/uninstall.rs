//! Sys-Conf entfernen (Etappe 7, Sicherheitsregel 23).
//!
//! * Nur auf Klick mit Bestätigung (Sheet in den Einstellungen). Das Frontend schickt nur zwei
//!   Häkchen (PawnIO ja/nein, Sicherung ja/nein) – **nie einen Pfad**. Was gelöscht wird, bestimmt
//!   `plan()` aus einer **festen Liste** von Orten, die Sys-Conf selbst anlegt.
//! * Nur das aktuelle Windows-Konto. Junctions und symbolische Links werden nie verfolgt (nur der
//!   Link selbst wird entfernt). Gesperrte Dateien werden übersprungen und gezählt.
//! * PawnIO zuerst: scheitert die Deinstallation oder bricht der Benutzer die UAC-Abfrage ab,
//!   passiert sonst nichts.
//! * Änderungen an Windows (Einstellungen, Modi, entfernte Apps, installierte Programme) bleiben.
//!   Die Daten für Rückgängig (perf-history.json) werden mit gelöscht.
//!
//! Je nach Installationsart (appmode.rs):
//! * **Installiert:** Datenordner `%APPDATA%\Sys-Conf`, Cache `%TEMP%\Sys-Conf`, Autostart-Eintrag,
//!   `%APPDATA%\app.sysconf.desktop` (falls vorhanden); WebView2-Daten
//!   `%LOCALAPPDATA%\app.sysconf.desktop` erst beim Beenden; danach startet Sys-Conf den
//!   Deinstaller des Installers (`uninstall.exe` im Installationsordner), der exe, Verknüpfungen
//!   und den Eintrag unter „Apps“ entfernt. Den Datenordner `%APPDATA%\Sys-Conf` entfernt der
//!   Tauri-Deinstaller NICHT (geprüft im NSIS-Template von tauri-cli 2.12.6) – darum macht es Sys-Conf.
//! * **Lose exe:** dieselben Spuren; die exe selbst kann sich nicht sauber selbst löschen und bleibt
//!   (Hinweis + „Ordner öffnen“).
//! * **Portabel:** nur Spuren auf DIESEM PC (Autostart, Dateien ausserhalb des Sticks). Der Stick
//!   (exe + Sys-Conf-Daten) bleibt unverändert.
//! * Gibt es auf dem PC zusätzlich eine installierte Sys-Conf, gehören `%APPDATA%\Sys-Conf`,
//!   WebView2-Daten und Cache ihr – dann werden sie nicht angefasst (Hinweis).
//!
//! **Gesperrte WebView2-Dateien:** Solange das Fenster lebt, hält WebView2 seinen Datenordner offen.
//! Sys-Conf löscht ihn darum im eigenen Prozess NACH dem Schliessen des Fensters (`on_exit`, mit
//! Wiederholungen bis ~15 s) und startet erst danach den Deinstaller. Bewusst **ohne** cmd,
//! PowerShell, geplante Aufgabe oder „beim Neustart löschen“ (bräuchte Adminrechte und liegt
//! ausserhalb von Sys-Conf): kein fremdes Programm, nichts bleibt im System hängen.

use crate::appmode::InstallMode;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Namen der Orte (fest, wie paths.rs, pawnio.rs und tauri.conf.json `identifier`).
pub const DATA_DIR: &str = "Sys-Conf";
pub const WEBVIEW_DIR: &str = "app.sysconf.desktop";
pub const TEMP_DIR: &str = "Sys-Conf";
/// Was als Sicherung in „Dokumente“ kopiert wird (nur diese, nur echte Dateien)
pub const PRESET_DIR: &str = "Presets";
pub const PRESET_EXT: &str = ".sysconf-preset.json";
pub const LOG_FILE: &str = "setup-log.json";

/// Wann wird gelöscht?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum When {
    /// sofort beim Klick auf „Entfernen“
    Now,
    /// nach dem Schliessen des Fensters (Dateien sind vorher gesperrt)
    Exit,
}

/// Ein Ort aus der festen Liste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    /// "data" | "webview" | "webview-roaming" | "temp"
    pub id: &'static str,
    pub label: &'static str,
    pub path: PathBuf,
    pub when: When,
}

/// Was die Umgebung hergibt (Windows liest es, Tests bauen es von Hand).
#[derive(Debug, Clone)]
pub struct Env {
    pub mode: InstallMode,
    pub exe: PathBuf,
    pub exe_dir: PathBuf,
    pub appdata: Option<PathBuf>,
    pub localappdata: Option<PathBuf>,
    pub temp: Option<PathBuf>,
    /// Es gibt eine installierte Sys-Conf an einem ANDEREN Ort als diese exe
    pub other_install: bool,
    /// Autostart-Wert „Sys-Conf“ (HKCU\…\Run), falls vorhanden
    pub run_value: Option<String>,
    pub pawnio_present: bool,
    pub pawnio_by_sysconf: bool,
    /// Datenordner, den DIESE Sys-Conf gerade benutzt (paths::location)
    pub data_in_use: Option<PathBuf>,
    /// WebView2 benutzt seinen Standardordner (%LOCALAPPDATA%\app.sysconf.desktop) → gesperrt bis zum Beenden
    pub default_webview: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PawnioChoice {
    pub default_on: bool,
    pub by_sysconf: bool,
}

/// Der Plan: genau das wird getan – nicht mehr.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub mode: InstallMode,
    pub targets: Vec<Target>,
    pub remove_run_value: bool,
    /// Deinstaller des Installers nach dem Beenden starten (nur „installiert“)
    pub uninstaller: Option<PathBuf>,
    pub pawnio: Option<PawnioChoice>,
    /// Sicherung von Presets/Protokoll anbieten (nur, wenn der Datenordner gelöscht wird)
    pub backup_offered: bool,
    /// Was bleibt (Sätze fürs Sheet)
    pub stays: Vec<String>,
    /// Sys-Conf muss sich danach beenden (Datenordner weg, WebView2 oder Deinstaller beim Beenden)
    pub exit_after: bool,
}

/// Zeigt der Autostart-Wert auf genau diese exe? (`"C:\…\sys-conf.exe" --tray`)
pub fn run_value_points_to(value: &str, exe: &Path) -> bool {
    let v = value.trim();
    let path = match v.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(""),
        None => v.split_whitespace().next().unwrap_or(""),
    };
    !path.is_empty() && path.eq_ignore_ascii_case(&exe.to_string_lossy())
}

/// Liegt `p` innerhalb von `dir` (oder ist es)? Windows: Gross/klein egal.
pub fn is_inside(p: &Path, dir: &Path) -> bool {
    let a = p.to_string_lossy().replace('/', "\\").to_lowercase();
    let b = dir.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    !b.is_empty() && (a == b || a.starts_with(&format!("{b}\\")))
}

/// Reiner Planer. `exists` prüft, ob ein Ort vorhanden ist (nur Vorhandenes kommt in den Plan).
pub fn plan(env: &Env, exists: &dyn Fn(&Path) -> bool) -> Plan {
    let mut targets = Vec::new();
    let mut stays = Vec::new();
    // Gemeinsame Daten (%APPDATA%\Sys-Conf, WebView2, Cache) gehören einer anderen, installierten
    // Sys-Conf, wenn diese hier nicht selbst die installierte ist.
    let shared_ok = env.mode == InstallMode::Installed || !env.other_install;
    if shared_ok {
        let cands: [(&'static str, &'static str, Option<PathBuf>, When); 4] = [
            ("data", "Datenordner (Einstellungen, Profile, Presets, Protokoll, Daten für Rückgängig)", env.appdata.as_ref().map(|d| d.join(DATA_DIR)), When::Now),
            ("temp", "Zwischenspeicher (Downloads von PawnIO)", env.temp.as_ref().map(|d| d.join(TEMP_DIR)), When::Now),
            ("webview-roaming", "WebView2-Profil (Roaming)", env.appdata.as_ref().map(|d| d.join(WEBVIEW_DIR)), When::Now),
            ("webview", "Daten der Oberfläche (WebView2: Anzeige-Einstellungen, Cache)", env.localappdata.as_ref().map(|d| d.join(WEBVIEW_DIR)), if env.default_webview { When::Exit } else { When::Now }),
        ];
        for (id, label, path, when) in cands {
            let Some(path) = path else { continue };
            // Nie etwas auf dem Stick bzw. im Ordner der exe
            if is_inside(&path, &env.exe_dir) || !exists(&path) {
                continue;
            }
            targets.push(Target { id, label, path, when });
        }
    } else {
        stays.push("Daten der installierten Sys-Conf auf diesem PC (Datenordner, Oberfläche, Zwischenspeicher) – sie gehören zu ihr und bleiben.".into());
    }
    let remove_run_value = env.run_value.as_deref().is_some_and(|v| run_value_points_to(v, &env.exe));
    if env.run_value.is_some() && !remove_run_value {
        stays.push("Autostart-Eintrag einer anderen Sys-Conf (zeigt nicht auf diese exe).".into());
    }
    let uninstaller = (env.mode == InstallMode::Installed).then(|| env.exe_dir.join(crate::appmode::UNINSTALLER));
    match env.mode {
        InstallMode::Installed => {}
        InstallMode::Loose => stays.push(format!("Die Datei sys-conf.exe in {} – sie kann sich nicht selbst löschen. Nach dem Beenden von Hand löschen.", env.exe_dir.display())),
        InstallMode::Portable => stays.push(format!("Der USB-Stick bzw. Ordner {} (sys-conf.exe und Sys-Conf-Daten) bleibt unverändert.", env.exe_dir.display())),
    }
    let pawnio = env.pawnio_present.then_some(PawnioChoice { default_on: env.pawnio_by_sysconf, by_sysconf: env.pawnio_by_sysconf });
    let backup_offered = targets.iter().any(|t| t.id == "data");
    // Beenden nötig, wenn ein gelöschter Ordner gerade benutzt wird (sonst schreibt Sys-Conf ihn
    // gleich wieder), WebView2 erst beim Beenden frei wird oder der Deinstaller folgt.
    let data_gone = targets.iter().any(|t| Some(&t.path) == env.data_in_use.as_ref());
    let exit_after = data_gone || targets.iter().any(|t| t.when == When::Exit) || uninstaller.is_some();
    Plan { mode: env.mode, targets, remove_run_value, uninstaller, pawnio, backup_offered, stays, exit_after }
}

/// Letzte Prüfung direkt vor dem Löschen: ist `path` genau ein Ort aus DIESEM Plan?
pub fn allowed(plan: &Plan, env: &Env, path: &Path) -> bool {
    plan.targets.iter().any(|t| t.path == path) && !is_inside(path, &env.exe_dir)
}

/// Freier Ordnername für die Sicherung: „Sys-Conf Sicherung 2026-12-16“, sonst „… (2)“ …
pub fn backup_name(date: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    let base = format!("Sys-Conf Sicherung {date}");
    if !taken(&base) {
        return Some(base);
    }
    (2..100).map(|n| format!("{base} ({n})")).find(|c| !taken(c))
}

/// Gehört eine Datei in die Sicherung? (Presets und Protokoll, sonst nichts)
pub fn is_backup_file(rel: &str) -> bool {
    let r = rel.replace('/', "\\");
    match r.split_once('\\') {
        None => r.eq_ignore_ascii_case(LOG_FILE),
        Some((dir, name)) => dir.eq_ignore_ascii_case(PRESET_DIR) && !name.contains('\\') && name.to_ascii_lowercase().ends_with(PRESET_EXT),
    }
}

// ---------------------------------------------------------------------------
// Löschen ohne Links zu folgen
// ---------------------------------------------------------------------------

/// Ist der Eintrag ein Link (Symlink, Junction, anderer Reparse-Punkt)? Dann nie hineingehen.
pub(crate) fn is_link(m: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        m.file_type().is_symlink() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        m.file_type().is_symlink()
    }
}

/// Ordner rekursiv löschen. Links werden nur als Link entfernt (nie das Ziel). Gesperrtes bleibt
/// und wird gezählt. Rückgabe: Anzahl Einträge, die nicht gelöscht werden konnten.
pub fn remove_tree(path: &Path) -> usize {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if is_link(&meta) {
        // Junction/Symlink auf einen Ordner: remove_dir entfernt nur den Link
        let r = if meta.is_dir() { std::fs::remove_dir(path) } else { std::fs::remove_file(path) };
        return usize::from(r.is_err());
    }
    if !meta.is_dir() {
        return usize::from(std::fs::remove_file(path).is_err());
    }
    let mut failed = 0;
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            failed += remove_tree(&e.path());
        }
    }
    if std::fs::remove_dir(path).is_err() && failed == 0 {
        failed = 1;
    }
    failed
}

// ---------------------------------------------------------------------------
// Ablauf
// ---------------------------------------------------------------------------

/// Für das Beenden vorgemerkt (WebView2-Ordner, Deinstaller). Setzt nur `run`.
struct ExitTasks {
    dirs: Vec<PathBuf>,
    uninstaller: Option<PathBuf>,
}
static AT_EXIT: Mutex<Option<ExitTasks>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub plan: Plan,
    /// Konto, unter dem Sys-Conf läuft (nur dieses wird aufgeräumt)
    pub account: String,
    /// läuft Sys-Conf unter einem anderen Konto als dem angemeldeten?
    pub other_account: Option<bool>,
    /// Anzahl Dateien, die eine Sicherung kopieren würde
    pub backup_files: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepResult {
    pub label: String,
    pub ok: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    /// "done" | "aborted" (PawnIO gescheitert/abgebrochen, Sicherung gescheitert)
    pub outcome: &'static str,
    pub message: String,
    pub steps: Vec<StepResult>,
    /// Was übrig bleibt (Sätze)
    pub stays: Vec<String>,
    /// Ordner der Sicherung (falls angelegt)
    pub backup_dir: Option<String>,
    pub exit_after: bool,
    pub mode: InstallMode,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::winreg::{delete_value, read_string, Root};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &str = "Sys-Conf";

    fn env_dir(name: &str) -> Option<PathBuf> {
        std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
    }

    pub fn env() -> Result<Env, String> {
        let info = crate::appmode::current()?;
        let other_install = info.install_location.as_ref().is_some_and(|l| {
            !crate::appmode::same_dir(&l.to_string_lossy(), &info.exe_dir.to_string_lossy()) && l.join("sys-conf.exe").is_file()
        });
        let p = crate::pawnio::status_now();
        Ok(Env {
            mode: info.mode,
            exe: info.exe,
            exe_dir: info.exe_dir,
            appdata: env_dir("APPDATA"),
            localappdata: env_dir("LOCALAPPDATA"),
            temp: Some(std::env::temp_dir()).filter(|p| p.is_absolute()),
            other_install,
            run_value: read_string(Root::CurrentUser, RUN_KEY, RUN_VALUE).ok().flatten(),
            pawnio_present: p.state != "missing",
            pawnio_by_sysconf: p.installed_by_sysconf,
            data_in_use: crate::paths::location().dir.clone(),
            default_webview: crate::paths::location().webview_dir.is_none(),
        })
    }

    fn exists(p: &Path) -> bool {
        std::fs::symlink_metadata(p).is_ok()
    }

    fn backup_sources(data: &Path) -> Vec<(PathBuf, String)> {
        let mut out = Vec::new();
        let regular = |p: &Path| std::fs::symlink_metadata(p).map(|m| m.is_file() && !is_link(&m)).unwrap_or(false);
        let log = data.join(LOG_FILE);
        if regular(&log) {
            out.push((log, LOG_FILE.to_string()));
        }
        let dir = data.join(PRESET_DIR);
        let dir_ok = std::fs::symlink_metadata(&dir).map(|m| m.is_dir() && !is_link(&m)).unwrap_or(false);
        if dir_ok {
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten().take(500) {
                    let name = e.file_name().to_string_lossy().to_string();
                    let rel = format!("{PRESET_DIR}\\{name}");
                    if is_backup_file(&rel) && regular(&e.path()) {
                        out.push((e.path(), rel));
                    }
                }
            }
        }
        out
    }

    pub fn preview() -> Result<Preview, String> {
        let env = env()?;
        let plan = plan(&env, &exists);
        let backup_files = plan.targets.iter().find(|t| t.id == "data").map(|t| backup_sources(&t.path).len()).unwrap_or(0);
        let acc = crate::system::accounts();
        Ok(Preview { plan, account: acc.user.clone(), other_account: acc.other(), backup_files })
    }

    fn today() -> String {
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        // SAFETY: GetLocalTime füllt nur die Struktur.
        let t = unsafe {
            let mut t = std::mem::zeroed();
            GetLocalTime(&mut t);
            t
        };
        format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
    }

    fn make_backup(data: &Path) -> Result<Option<PathBuf>, String> {
        let files = backup_sources(data);
        if files.is_empty() {
            return Ok(None);
        }
        let docs = crate::report::documents_dir().ok_or("Der Ordner „Dokumente“ ist unbekannt.")?;
        let name = backup_name(&today(), |n| docs.join(n).exists()).ok_or("Kein freier Ordnername in „Dokumente“.")?;
        let dest = docs.join(name);
        std::fs::create_dir(&dest).map_err(|e| format!("Sicherungsordner nicht anlegbar: {e}"))?;
        for (src, rel) in files {
            let to = dest.join(&rel);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("Sicherung gescheitert: {e}"))?;
            }
            std::fs::copy(&src, &to).map_err(|e| format!("Sicherung von {rel} gescheitert: {e}"))?;
        }
        Ok(Some(dest))
    }

    pub fn run(with_pawnio: bool, with_backup: bool, progress: &dyn Fn(&str)) -> Result<RunResult, String> {
        // Nicht gleichzeitig mit Leistung/Einrichten schreiben (dasselbe Schloss)
        let _running = crate::perf::exec::APPLYING.try_lock().map_err(|_| "Leistung oder Einrichten wendet gerade etwas an – bitte warten.")?;
        let env = env()?;
        let plan = plan(&env, &exists);
        let mut steps = Vec::new();
        let abort = |steps: Vec<StepResult>, msg: String| RunResult { outcome: "aborted", message: msg, steps, stays: Vec::new(), backup_dir: None, exit_after: false, mode: env.mode };

        // 1. PawnIO zuerst – scheitert es, passiert sonst nichts
        if with_pawnio && plan.pawnio.is_some() {
            progress("PawnIO wird deinstalliert …");
            match crate::pawnio::uninstall_now() {
                Ok(r) if matches!(r.outcome, crate::pawnio::Outcome::Done | crate::pawnio::Outcome::RebootRequired) => {
                    steps.push(StepResult { label: "PawnIO deinstalliert".into(), ok: true, detail: Some(r.message) });
                }
                Ok(r) => {
                    steps.push(StepResult { label: "PawnIO".into(), ok: false, detail: Some(r.message.clone()) });
                    return Ok(abort(steps, format!("PawnIO wurde nicht deinstalliert ({}) – Sys-Conf hat sonst nichts verändert.", r.message)));
                }
                Err(e) => {
                    steps.push(StepResult { label: "PawnIO".into(), ok: false, detail: Some(e.clone()) });
                    return Ok(abort(steps, format!("PawnIO wurde nicht deinstalliert ({e}) – Sys-Conf hat sonst nichts verändert.")));
                }
            }
        }

        // 2. Sicherung – scheitert sie, wird nichts gelöscht
        let mut backup_dir = None;
        if with_backup && plan.backup_offered {
            if let Some(data) = plan.targets.iter().find(|t| t.id == "data") {
                progress("Presets und Protokoll werden gesichert …");
                match make_backup(&data.path) {
                    Ok(d) => {
                        if let Some(d) = &d {
                            steps.push(StepResult { label: "Sicherung angelegt".into(), ok: true, detail: Some(d.display().to_string()) });
                        }
                        backup_dir = d;
                    }
                    Err(e) => {
                        steps.push(StepResult { label: "Sicherung".into(), ok: false, detail: Some(e.clone()) });
                        return Ok(abort(steps, format!("{e} – darum wurde nichts gelöscht.")));
                    }
                }
            }
        }

        // 3. Autostart (nur, wenn er auf diese exe zeigt)
        if plan.remove_run_value {
            let r = delete_value(Root::CurrentUser, RUN_KEY, RUN_VALUE);
            steps.push(StepResult { label: "Autostart-Eintrag entfernt".into(), ok: r.is_ok(), detail: r.err() });
        }

        // 4. Sofort löschbare Orte
        let mut stays = plan.stays.clone();
        for t in plan.targets.iter().filter(|t| t.when == When::Now) {
            if !allowed(&plan, &env, &t.path) {
                continue;
            }
            progress(t.label);
            let failed = remove_tree(&t.path);
            if failed == 0 {
                steps.push(StepResult { label: format!("{} gelöscht", t.label), ok: true, detail: Some(t.path.display().to_string()) });
            } else {
                steps.push(StepResult { label: t.label.to_string(), ok: false, detail: Some(format!("{failed} Einträge gesperrt – bleiben in {}", t.path.display())) });
                stays.push(format!("{}: {failed} gesperrte Einträge in {}", t.label, t.path.display()));
            }
        }

        // 5. Beim Beenden: WebView2-Daten, danach Deinstaller
        let exit_dirs: Vec<PathBuf> = plan.targets.iter().filter(|t| t.when == When::Exit && allowed(&plan, &env, &t.path)).map(|t| t.path.clone()).collect();
        let uninstaller = plan.uninstaller.clone().filter(|u| u.is_file());
        if plan.uninstaller.is_some() && uninstaller.is_none() {
            stays.push("Der Deinstaller (uninstall.exe) fehlt – Sys-Conf bitte über Windows → Apps entfernen.".into());
        }
        if !exit_dirs.is_empty() || uninstaller.is_some() {
            *AT_EXIT.lock().unwrap_or_else(|e| e.into_inner()) = Some(ExitTasks { dirs: exit_dirs, uninstaller });
        }
        let message = match env.mode {
            InstallMode::Installed => "Erledigt. Beim Beenden löscht Sys-Conf die Daten der Oberfläche und startet dann den Windows-Deinstaller.",
            InstallMode::Loose => "Erledigt. Beim Beenden löscht Sys-Conf die Daten der Oberfläche. Die Datei sys-conf.exe bitte danach von Hand löschen.",
            InstallMode::Portable => "Erledigt. Die Spuren auf diesem PC sind entfernt, der Stick ist unverändert.",
        };
        Ok(RunResult { outcome: "done", message: message.into(), steps, stays, backup_dir: backup_dir.map(|d| d.display().to_string()), exit_after: plan.exit_after, mode: env.mode })
    }

    /// Beim Beenden (RunEvent::Exit): vorgemerkte Ordner löschen (WebView2 gibt sie erst frei,
    /// wenn seine Prozesse weg sind → wiederholen, höchstens ~15 s), danach den Deinstaller starten.
    pub fn on_exit() {
        let Some(tasks) = AT_EXIT.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        for dir in &tasks.dirs {
            for _ in 0..50 {
                if remove_tree(dir) == 0 || !exists(dir) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
        }
        if let Some(u) = tasks.uninstaller {
            // Eigener Deinstaller des Installers: fester Pfad, keine Argumente, keine Shell. Er zeigt
            // sein eigenes Fenster; der Benutzer bestätigt dort.
            let _ = std::process::Command::new(u).spawn();
        }
    }

    pub fn open_folder() -> Result<(), String> {
        let info = crate::appmode::current()?;
        crate::desktop::shell_open(&info.exe_dir.display().to_string()).map_err(|_| "Der Ordner konnte nicht geöffnet werden.".into())
    }
}

#[cfg(windows)]
pub use imp::on_exit;

#[cfg(not(windows))]
pub fn on_exit() {}

#[tauri::command]
pub async fn uninstall_preview() -> Result<Preview, String> {
    #[cfg(windows)]
    {
        crate::blocking(imp::preview).await
    }
    #[cfg(not(windows))]
    Err("Nur unter Windows verfügbar.".into())
}

/// Ausführen. Nur zwei Häkchen vom Frontend – kein Pfad, keine Liste.
#[tauri::command]
pub async fn uninstall_run(app: tauri::AppHandle, pawnio: bool, backup: bool) -> Result<RunResult, String> {
    #[cfg(windows)]
    {
        use tauri::Emitter;
        crate::blocking(move || imp::run(pawnio, backup, &|s| drop(app.emit("uninstall-progress", s)))).await
    }
    #[cfg(not(windows))]
    {
        let _ = (app, pawnio, backup);
        Err("Nur unter Windows verfügbar.".into())
    }
}

/// Sys-Conf beenden (danach laufen die vorgemerkten Schritte in `on_exit`).
#[tauri::command]
pub fn uninstall_finish(app: tauri::AppHandle) {
    app.exit(0);
}

/// Ordner der exe öffnen (lose exe: von Hand löschen).
#[tauri::command]
pub fn uninstall_open_folder() -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::open_folder()
    }
    #[cfg(not(windows))]
    Err("Nur unter Windows verfügbar.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(mode: InstallMode, exe_dir: &str) -> Env {
        Env {
            mode,
            exe: PathBuf::from(format!("{exe_dir}\\sys-conf.exe")),
            exe_dir: PathBuf::from(exe_dir),
            appdata: Some(PathBuf::from(r"C:\Users\a\AppData\Roaming")),
            localappdata: Some(PathBuf::from(r"C:\Users\a\AppData\Local")),
            temp: Some(PathBuf::from(r"C:\Users\a\AppData\Local\Temp")),
            other_install: false,
            run_value: None,
            pawnio_present: false,
            pawnio_by_sysconf: false,
            data_in_use: match mode {
                InstallMode::Portable => Some(PathBuf::from(format!("{exe_dir}\\Sys-Conf-Daten"))),
                _ => Some(PathBuf::from(r"C:\Users\a\AppData\Roaming\Sys-Conf")),
            },
            default_webview: mode != InstallMode::Portable,
        }
    }
    const ALL: &dyn Fn(&Path) -> bool = &|_| true;
    fn ids(p: &Plan) -> Vec<&str> {
        p.targets.iter().map(|t| t.id).collect()
    }
    /// Feste Liste: jeder Ort ist genau einer dieser Pfade
    fn fixed(e: &Env) -> Vec<PathBuf> {
        let a = e.appdata.clone().unwrap();
        let l = e.localappdata.clone().unwrap();
        let t = e.temp.clone().unwrap();
        vec![a.join("Sys-Conf"), a.join("app.sysconf.desktop"), l.join("app.sysconf.desktop"), t.join("Sys-Conf")]
    }

    #[test]
    fn installiert() {
        let mut e = env(InstallMode::Installed, r"C:\Users\a\AppData\Local\Sys-Conf");
        e.run_value = Some(format!("\"{}\" --tray", e.exe.display()));
        let p = plan(&e, ALL);
        assert_eq!(ids(&p), ["data", "temp", "webview-roaming", "webview"]);
        assert!(p.targets.iter().all(|t| fixed(&e).contains(&t.path)), "nur feste Orte");
        assert_eq!(p.targets.iter().find(|t| t.id == "webview").unwrap().when, When::Exit, "WebView2 erst beim Beenden");
        assert!(p.remove_run_value);
        let u = p.uninstaller.clone().expect("Deinstaller");
        assert!(u.ends_with("uninstall.exe") && is_inside(&u, &e.exe_dir), "nur der eigene Deinstaller im Installationsordner");
        assert!(p.exit_after && p.backup_offered);
    }

    #[test]
    fn lose_exe() {
        let p = plan(&env(InstallMode::Loose, r"C:\Users\a\Downloads"), ALL);
        assert_eq!(ids(&p), ["data", "temp", "webview-roaming", "webview"]);
        assert!(p.uninstaller.is_none(), "nie ein fremder Deinstaller");
        assert!(p.stays.iter().any(|s| s.contains("sys-conf.exe")), "exe bleibt – mit Hinweis");
        // Daneben eine installierte Sys-Conf: deren Daten nicht anfassen
        let mut e = env(InstallMode::Loose, r"C:\Users\a\Downloads");
        e.other_install = true;
        let p = plan(&e, ALL);
        assert!(p.targets.is_empty() && !p.backup_offered);
        assert!(p.stays.iter().any(|s| s.contains("installierten Sys-Conf")));
    }

    #[test]
    fn portabel_laesst_den_stick_in_ruhe() {
        let mut e = env(InstallMode::Portable, r"E:\Tools\Sys-Conf");
        let p = plan(&e, ALL);
        assert!(p.targets.iter().all(|t| !is_inside(&t.path, Path::new(r"E:\Tools\Sys-Conf"))), "nichts auf dem Stick");
        assert!(!p.exit_after, "portabel: weiterlaufen");
        assert!(p.uninstaller.is_none());
        assert!(p.stays.iter().any(|s| s.contains("bleibt unverändert")));
        // Installierte Sys-Conf auf dem PC → deren Daten bleiben
        e.other_install = true;
        let p = plan(&e, ALL);
        assert!(p.targets.is_empty());
        // Selbst wenn ein Ort (absurd) auf dem Stick läge: ausgelassen
        let mut e = env(InstallMode::Portable, r"E:\X");
        e.appdata = Some(PathBuf::from(r"E:\X\Daten"));
        let p = plan(&e, ALL);
        assert!(p.targets.iter().all(|t| !is_inside(&t.path, Path::new(r"E:\X"))));
        assert!(!allowed(&p, &e, Path::new(r"E:\X\Daten\Sys-Conf")));
    }

    #[test]
    fn nur_vorhandenes_und_nur_eigener_autostart() {
        let mut e = env(InstallMode::Installed, r"C:\P");
        e.run_value = Some("\"D:\\Andere\\sys-conf.exe\" --tray".into());
        let p = plan(&e, &|p: &Path| p.ends_with("Sys-Conf") && p.starts_with(r"C:\Users\a\AppData\Roaming"));
        assert_eq!(ids(&p), ["data"], "nur vorhandene Orte");
        assert!(!p.remove_run_value, "fremder Autostart bleibt");
        assert!(run_value_points_to("\"C:\\P\\SYS-CONF.EXE\" --tray", Path::new(r"C:\P\sys-conf.exe")));
        assert!(!run_value_points_to("C:\\P\\sys-conf.exe.bak --tray", Path::new(r"C:\P\sys-conf.exe")));
    }

    #[test]
    fn nie_ein_freier_pfad() {
        let e = env(InstallMode::Installed, r"C:\P");
        let p = plan(&e, ALL);
        for bad in [r"C:\", r"C:\Windows", r"C:\Users\a", r"C:\Users\a\AppData\Roaming", r"C:\Users\a\Documents"] {
            assert!(!allowed(&p, &e, Path::new(bad)), "{bad} darf nie gelöscht werden");
        }
    }

    #[test]
    fn pawnio_wahl() {
        let mut e = env(InstallMode::Installed, r"C:\P");
        assert!(plan(&e, ALL).pawnio.is_none(), "kein PawnIO → kein Häkchen");
        e.pawnio_present = true;
        assert_eq!(plan(&e, ALL).pawnio, Some(PawnioChoice { default_on: false, by_sysconf: false }), "fremd installiert → aus");
        e.pawnio_by_sysconf = true;
        assert_eq!(plan(&e, ALL).pawnio, Some(PawnioChoice { default_on: true, by_sysconf: true }));
    }

    #[test]
    fn sicherung() {
        assert!(is_backup_file("setup-log.json"));
        assert!(is_backup_file("Presets\\Büro.sysconf-preset.json"));
        assert!(!is_backup_file("config.json"), "Einstellungen nicht");
        assert!(!is_backup_file("perf-history.json"), "Rückgängig-Daten nicht");
        assert!(!is_backup_file("Presets\\x.json"));
        assert!(!is_backup_file("Presets\\a\\b.sysconf-preset.json"));
        assert_eq!(backup_name("2026-12-16", |_| false).unwrap(), "Sys-Conf Sicherung 2026-12-16");
        assert_eq!(backup_name("2026-12-16", |n| !n.ends_with("(3)")).unwrap(), "Sys-Conf Sicherung 2026-12-16 (3)");
    }

    #[test]
    fn loeschen_folgt_keinem_link() {
        let base = std::env::temp_dir().join(format!("sysconf-uninst-test-{}", std::process::id()));
        let keep = base.join("draussen");
        let tree = base.join("Sys-Conf");
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::write(keep.join("wichtig.txt"), b"bleibt").unwrap();
        std::fs::create_dir_all(tree.join("Presets")).unwrap();
        std::fs::write(tree.join("config.json"), b"{}").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&keep, tree.join("link")).unwrap();
        assert_eq!(remove_tree(&tree), 0);
        assert!(!tree.exists());
        assert!(keep.join("wichtig.txt").exists(), "Ziel eines Links bleibt unangetastet");
        let _ = std::fs::remove_dir_all(&base);
    }
}
