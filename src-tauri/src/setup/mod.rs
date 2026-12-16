//! Modul „Einrichten“ (Etappe 5): Apps entfernen, Einstellungen, Programme (winget), Updates, Presets.
//!
//! Riskanter als Leistung, weil zwei Dinge dazukommen, die kein Snapshot zurückdrehen kann:
//! Apps entfernen und Programme installieren. Darum gelten die 11 Regeln aus Etappe 4 weiter und
//! zusätzlich die Regeln 12–20 (CLAUDE.md). Kurz:
//! * **Vormerken statt ausführen.** Das Frontend merkt vor; [Anwenden …] → `setup_plan` (rein:
//!   `plan_setup`) → Sheet zeigt genau diese Schritte → `setup_apply(planId, Bestätigungen)` führt
//!   genau diese Schritte aus. Schrittarten: `Einstellung`, `AppEntfernen`, `ProgrammInstallieren`.
//! * **Reihenfolge:** Snapshot → Gruppe 1 (Einstellungen, Schreibweg aus Etappe 4) → Gruppe 2
//!   (Apps) → Gruppe 3 (Programme). Gruppen 2 und 3 nur mit Häkchen im Sheet, Gruppe 3 zusätzlich
//!   nur mit dem Lizenzhäkchen. Abbrechen gilt zwischen zwei Schritten, nie mittendrin.
//! * Klappt der Snapshot nicht, wird in Gruppe 1 nichts geändert; 2 und 3 laufen trotzdem, wenn
//!   sie bestätigt sind (sie hängen nicht vom Snapshot ab).
//! * Jeder ausgeführte Schritt landet sofort im Protokoll (`log.rs`).

pub mod appx;
pub mod log;
pub mod presets;
pub mod settings;
pub mod updates;
pub mod winget;

use crate::perf::exec::{Io, Outcome, OutcomeRow};
use crate::perf::plan::{self as pplan, Action, Change, Origin, Step};
use crate::perf::{self, PerfValue};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Typen
// ---------------------------------------------------------------------------

/// Schrittart (verbindliche Namen aus dem Auftrag).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StepKind {
    Einstellung,
    AppEntfernen,
    ProgrammInstallieren,
    /// Etappe 7: Reparatur aus dem Modul Checks (nur fürs Protokoll)
    Reparatur,
}

/// Ergebnis je Schritt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RowResult {
    /// erledigt
    Done,
    /// schon erledigt
    AlreadyDone,
    /// übersprungen (Grund)
    Skipped,
    /// fehlgeschlagen (Grund)
    Failed,
    /// erledigt, Neustart nötig
    RebootNeeded,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramWish {
    pub id: String,
    /// stammt aus einem Preset (nur dann sind IDs ausserhalb der kuratierten Liste erlaubt)
    #[serde(default)]
    pub from_preset: bool,
}

/// Was das Frontend schickt: nur IDs und erlaubte Werte.
#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SetupRequest {
    #[serde(default)]
    pub settings: Vec<Change>,
    #[serde(default)]
    pub apps: Vec<String>,
    #[serde(default)]
    pub programs: Vec<ProgramWish>,
    /// „Für alle Konten und neue Konten verhindern“ (sonst nur dieses Konto)
    #[serde(default)]
    pub all_users: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupStep {
    pub kind: StepKind,
    pub id: String,
    pub label: String,
    /// Hersteller (Apps/Programme)
    pub publisher: String,
    /// Einstellungen: „jetzt → neu“
    pub from_text: String,
    pub to_text: String,
    pub action: Action,
    pub reason: String,
    pub notes: Vec<String>,
    /// Programm aus einem Preset, nicht von Sys-Conf geprüft
    pub custom: bool,
    /// Zeilengruppe (mehrere Registry-Werte = eine Zeile)
    pub ui_group: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupPlan {
    pub id: u64,
    pub steps: Vec<SetupStep>,
    pub notes: Vec<String>,
    pub all_users: bool,
    pub admin: bool,
    /// Anzahl auszuführender Schritte je Gruppe
    pub settings_count: usize,
    pub apps_count: usize,
    pub programs_count: usize,
}

/// Häkchen im Sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Ack {
    /// „Ich weiss, dass dies nicht über Sys-Conf rückgängig gemacht wird“ (Apps)
    #[serde(default)]
    pub apps: bool,
    /// dasselbe für Programme
    #[serde(default)]
    pub programs: bool,
    /// „Ich akzeptiere die Lizenzbedingungen …“ – nur dann `--accept-…`
    #[serde(default)]
    pub licenses: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupRow {
    pub kind: StepKind,
    pub id: String,
    pub label: String,
    pub result: RowResult,
    pub reason: String,
    pub from_text: String,
    pub to_text: String,
    /// bereinigte letzte Zeilen von winget (nur Anzeige, nie gespeichert)
    pub output: String,
    pub needs_admin: bool,
    pub ui_group: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupResult {
    /// Snapshot der Einstellungen (leer = keiner nötig oder nicht möglich)
    pub snapshot_id: String,
    /// Snapshot fehlgeschlagen → Grund
    pub snapshot_error: Option<String>,
    pub rows: Vec<SetupRow>,
    pub cancelled: bool,
    pub done: usize,
    pub failed: usize,
    pub reboot: bool,
    /// Protokoll konnte nicht geschrieben werden
    pub log_error: Option<String>,
}

// ---------------------------------------------------------------------------
// Planen (rein, getestet)
// ---------------------------------------------------------------------------

pub const NOTE_REPROVISION: &str = "Grosse Windows-Updates (Funktionsupdates) können einzelne Apps wieder bereitstellen.";
pub const NOTE_ALL_USERS: &str = "Für alle Konten: Die Apps werden für alle Benutzer entfernt, und neue Konten bekommen sie nicht mehr.";
pub const NOTE_OWN_ACCOUNT: &str = "Nur für dein Konto: Andere Benutzer auf diesem PC behalten die Apps.";
pub const NOT_ADMIN: &str = "Für alle Konten nur mit Adminrechten möglich.";
pub const MAX_ITEMS: usize = 500;

/// Zustand, den der Planer kennen muss (aus Windows gelesen).
pub struct PlanInput<'a> {
    /// installierte Pakete oder Grund, warum die Paketverwaltung fehlt
    pub installed: Result<&'a [appx::InstalledPkg], &'a str>,
    pub winget: &'a winget::WingetInfo,
    pub admin: bool,
    /// Prozess- und Sitzungskonto (Hinweis bei Programmen „nur dieses Konto“)
    pub accounts: &'a crate::system::Accounts,
}

fn setting_step(s: &Step) -> SetupStep {
    let mut notes = s.notes.clone();
    if s.action == Action::Change {
        if let Some(n) = settings::effect_note(&s.id) {
            notes.push(n.into());
        }
    }
    SetupStep {
        kind: StepKind::Einstellung,
        id: s.id.clone(),
        label: s.label.clone(),
        publisher: String::new(),
        from_text: s.from_text.clone(),
        to_text: s.to_text.clone(),
        action: s.action,
        reason: s.reason.clone(),
        notes,
        custom: false,
        ui_group: s.ui_group.clone(),
    }
}

/// Einstellungs-Schritte (aus `perf::plan::plan_steps`) + Apps + Programme → Schritte in der
/// festen Reihenfolge Gruppe 1, 2, 3. Unbekannte IDs/Doppeltes → Err (ganzer Plan abgewiesen).
pub fn plan_setup(setting_steps: &[Step], req: &SetupRequest, input: &PlanInput) -> Result<Vec<SetupStep>, String> {
    if req.settings.len() + req.apps.len() + req.programs.len() > MAX_ITEMS {
        return Err("Zu viele Änderungen auf einmal.".into());
    }
    let mut out: Vec<SetupStep> = setting_steps.iter().map(setting_step).collect();

    // Gruppe 2: Apps (in der Reihenfolge der festen Liste)
    for (i, id) in req.apps.iter().enumerate() {
        if req.apps[..i].contains(id) {
            return Err(format!("Doppelte App im Plan: {}", appx::short(id)));
        }
        if appx::app(id).is_none() {
            return Err(format!("Unbekannte App: {}", appx::short(id)));
        }
    }
    for a in appx::APPS.iter().filter(|a| req.apps.iter().any(|x| x == a.id)) {
        let mut st = SetupStep {
            kind: StepKind::AppEntfernen,
            id: a.id.into(),
            label: a.label.into(),
            publisher: a.publisher.into(),
            from_text: String::new(),
            to_text: String::new(),
            action: Action::Change,
            reason: String::new(),
            notes: a.note.map(|n| vec![n.to_string()]).unwrap_or_default(),
            custom: false,
            ui_group: None,
        };
        match input.installed {
            Err(why) => {
                st.action = Action::Skip;
                st.reason = format!("Auf diesem System nicht verfügbar: {why}");
            }
            Ok(list) => {
                let found = appx::resolve(a.id, list)?;
                if found.is_empty() {
                    st.action = Action::Same;
                    st.reason = "Ist nicht (mehr) installiert.".into();
                } else if req.all_users && !input.admin {
                    st.action = Action::Skip;
                    st.reason = NOT_ADMIN.into();
                }
            }
        }
        out.push(st);
    }

    // Gruppe 3: Programme (in der gewünschten Reihenfolge)
    for (i, w) in req.programs.iter().enumerate() {
        // Alias (z. B. Mozilla.Firefox → Mozilla.Firefox.de) zählt als dasselbe Programm
        let canon = winget::canonical(&w.id);
        if req.programs[..i].iter().any(|x| winget::canonical(&x.id).eq_ignore_ascii_case(&canon)) {
            return Err(format!("Doppeltes Programm im Plan: {}", appx::short(&w.id)));
        }
        let mut st = SetupStep {
            kind: StepKind::ProgrammInstallieren,
            id: w.id.clone(),
            label: w.id.clone(),
            publisher: String::new(),
            from_text: String::new(),
            to_text: String::new(),
            action: Action::Change,
            reason: String::new(),
            notes: Vec::new(),
            custom: false,
            ui_group: None,
        };
        if let Some(p) = winget::curated(&w.id) {
            st.id = p.id.into();
            st.label = p.name.into();
            st.publisher = p.publisher.into();
            // Hinweis (z. B. WizTree-Lizenz) auch im Anwenden-Sheet
            if let Some(n) = p.note {
                st.notes.push(n.into());
            }
            // Installation „pro Benutzer“ mit Adminrechten: landet im Konto, unter dem Sys-Conf läuft
            if p.scope == winget::Scope::User && input.admin {
                match input.accounts.other() {
                    Some(true) => st.notes.push(winget::other_account_note(&input.accounts.user, input.accounts.session_user.as_deref().unwrap_or(""))),
                    Some(false) => {}
                    None => st.notes.push(winget::ADMIN_SCOPE_NOTE.into()),
                }
            }
        } else if !w.from_preset {
            return Err(format!("„{}“ steht nicht in der Liste der Programme.", appx::short(&w.id)));
        } else if winget::valid_custom_id(&w.id) {
            st.custom = true;
            st.publisher = "aus dem Preset, nicht von Sys-Conf geprüft".into();
        } else {
            st.label = appx::short(&w.id);
            st.action = Action::Skip;
            st.reason = "Ungültige Paket-ID – wird nie ausgeführt.".into();
        }
        if st.action == Action::Change && !input.winget.available {
            st.action = Action::Skip;
            st.reason = "winget ist auf diesem Konto nicht verfügbar.".into();
        }
        out.push(st);
    }
    Ok(out)
}

/// Hinweise oben im Sheet (zusätzlich zu den Kopfsätzen der Gruppen).
pub fn plan_notes(steps: &[SetupStep], all_users: bool, perf_notes: &[String]) -> Vec<String> {
    let mut n: Vec<String> = perf_notes.to_vec();
    if steps.iter().any(|s| s.kind == StepKind::AppEntfernen && s.action == Action::Change) {
        n.push(if all_users { NOTE_ALL_USERS } else { NOTE_OWN_ACCOUNT }.into());
        if all_users {
            n.push(NOTE_REPROVISION.into());
        }
    }
    if steps.iter().any(|s| s.kind == StepKind::ProgrammInstallieren && s.custom && s.action == Action::Change) {
        n.push("Mindestens ein Programm stammt aus dem Preset und steht nicht in der Liste von Sys-Conf – bitte prüfen, ob du ihm vertraust.".into());
    }
    n
}

// ---------------------------------------------------------------------------
// Ausführen (Ablauf rein, Windows über eingespritzte Funktionen – in Tests ersetzt)
// ---------------------------------------------------------------------------

/// Die „Hände“ des Ablaufs. In Tests ein Speicher, sonst Windows.
pub trait Hands {
    /// Snapshot ALLER verwalteten Einstellungen schreiben. Ok(id) / Err(Grund)
    fn snapshot(&mut self) -> Result<String, String>;
    /// Einstellungs-Schritte ausführen (Schreibweg aus Etappe 4)
    fn settings(&mut self, steps: &[Step], cancel: &AtomicBool) -> (Vec<OutcomeRow>, bool);
    /// App entfernen (ID der festen Liste)
    fn remove_app(&mut self, id: &str, all_users: bool) -> (RowResult, String);
    /// Programm installieren → (Ergebnis, Grund, bereinigte Ausgabe)
    fn install(&mut self, id: &str, accept_licenses: bool) -> (RowResult, String, String);
    /// Ein Ergebnis ins Protokoll (sofort, damit es auch bei einem Absturz da ist)
    fn log(&mut self, row: &SetupRow);
    fn progress(&mut self, group: u8, done: usize, total: usize, label: &str);
}

fn row_of(s: &SetupStep, result: RowResult, reason: impl Into<String>) -> SetupRow {
    let reason = reason.into();
    SetupRow {
        kind: s.kind,
        id: s.id.clone(),
        label: s.label.clone(),
        result,
        needs_admin: reason.contains("Adminrechte"),
        reason,
        from_text: s.from_text.clone(),
        to_text: s.to_text.clone(),
        output: String::new(),
        ui_group: s.ui_group.clone(),
    }
}

fn from_perf(r: &OutcomeRow) -> SetupRow {
    let result = match r.result {
        Outcome::Changed => RowResult::Done,
        Outcome::Same => RowResult::AlreadyDone,
        Outcome::Skipped => RowResult::Skipped,
        Outcome::Failed => RowResult::Failed,
    };
    SetupRow {
        kind: StepKind::Einstellung,
        id: r.id.clone(),
        label: r.label.clone(),
        result,
        reason: r.reason.clone(),
        from_text: r.from_text.clone(),
        to_text: r.to_text.clone(),
        output: String::new(),
        needs_admin: r.needs_admin,
        ui_group: r.ui_group.clone(),
    }
}

pub const NOT_ACKED: &str = "Nicht bestätigt – nicht ausgeführt.";
pub const STOPPED: &str = "Angehalten – nicht ausgeführt.";

/// Der Ablauf von [Anwenden] (verbindlich, getestet).
pub fn run(plan_steps: &[SetupStep], setting_steps: &[Step], all_users: bool, ack: Ack, hands: &mut dyn Hands, cancel: &AtomicBool) -> SetupResult {
    let mut rows: Vec<SetupRow> = Vec::new();
    let mut snapshot_id = String::new();
    let mut snapshot_error = None;
    let mut cancelled = false;

    // 1. Snapshot + Gruppe 1 (nur wenn sich überhaupt etwas ändert)
    let changes = setting_steps.iter().filter(|s| s.action == Action::Change).count();
    if changes > 0 {
        hands.progress(1, 0, changes, "Sicherung wird angelegt …");
        match hands.snapshot() {
            Ok(id) => {
                snapshot_id = id;
                let (perf_rows, c) = hands.settings(setting_steps, cancel);
                cancelled |= c;
                for r in &perf_rows {
                    let row = from_perf(r);
                    if r.result != Outcome::Same {
                        hands.log(&row);
                    }
                    rows.push(row);
                }
            }
            Err(e) => {
                let why = format!("Sicherung nicht möglich – keine Einstellung geändert ({e}).");
                for s in plan_steps.iter().filter(|s| s.kind == StepKind::Einstellung) {
                    let r = if s.action == Action::Change { row_of(s, RowResult::Skipped, why.clone()) } else { row_of(s, RowResult::Skipped, s.reason.clone()) };
                    rows.push(r);
                }
                snapshot_error = Some(e);
            }
        }
    } else {
        for s in plan_steps.iter().filter(|s| s.kind == StepKind::Einstellung) {
            rows.push(row_of(s, if s.action == Action::Same { RowResult::AlreadyDone } else { RowResult::Skipped }, s.reason.clone()));
        }
    }

    // 2. Apps, 3. Programme – je Schritt: angehalten? bestätigt?
    for (group, kind) in [(2u8, StepKind::AppEntfernen), (3u8, StepKind::ProgrammInstallieren)] {
        let steps: Vec<&SetupStep> = plan_steps.iter().filter(|s| s.kind == kind).collect();
        let total = steps.iter().filter(|s| s.action == Action::Change).count();
        let confirmed = match kind {
            StepKind::AppEntfernen => ack.apps,
            _ => ack.programs && ack.licenses,
        };
        let mut done = 0;
        for s in steps {
            match s.action {
                Action::Same => rows.push(row_of(s, RowResult::AlreadyDone, s.reason.clone())),
                Action::Skip => rows.push(row_of(s, RowResult::Skipped, s.reason.clone())),
                Action::Change => {
                    if !confirmed {
                        rows.push(row_of(s, RowResult::Skipped, NOT_ACKED));
                        continue;
                    }
                    if cancelled || cancel.load(Ordering::SeqCst) {
                        cancelled = true;
                        let r = row_of(s, RowResult::Skipped, STOPPED);
                        hands.log(&r);
                        rows.push(r);
                        continue;
                    }
                    hands.progress(group, done, total, &s.label);
                    let row = if kind == StepKind::AppEntfernen {
                        let (res, why) = hands.remove_app(&s.id, all_users);
                        row_of(s, res, why)
                    } else {
                        let (res, why, out) = hands.install(&s.id, ack.licenses);
                        SetupRow { output: out, ..row_of(s, res, why) }
                    };
                    hands.log(&row);
                    rows.push(row);
                    done += 1;
                    hands.progress(group, done, total, &s.label);
                }
            }
        }
    }

    let done = rows.iter().filter(|r| matches!(r.result, RowResult::Done | RowResult::RebootNeeded)).count();
    let failed = rows.iter().filter(|r| r.result == RowResult::Failed).count();
    let reboot = rows.iter().any(|r| r.result == RowResult::RebootNeeded);
    SetupResult { snapshot_id, snapshot_error, rows, cancelled, done, failed, reboot, log_error: None }
}

// ---------------------------------------------------------------------------
// Zustand (für die Seite) – liest nur
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppsState {
    pub available: bool,
    pub reason: String,
    pub rows: Vec<appx::AppRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramInfo {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub summary: String,
    /// Hinweis (z. B. Lizenz im Firmeneinsatz) – steht in der Zeile und im Anwenden-Sheet
    pub note: Option<String>,
    /// „browser“ | „other“
    pub group: winget::Group,
    /// Link-ID der Herstellerseite (links.rs) – nur Browser
    pub link: Option<String>,
    /// „machine“ | „user“ (laut Manifest)
    pub scope: winget::Scope,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardInfo {
    /// „Deutsch (Schweiz)“
    pub language: String,
    /// „Swiss German“ (Name des Layouts laut Windows)
    pub layout: String,
    /// KLID „00000807“
    pub id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupState {
    pub apps: AppsState,
    pub winget: winget::WingetInfo,
    pub programs: Vec<ProgramInfo>,
    pub admin: bool,
    /// Sys-Conf läuft unter einem anderen Konto als dem angemeldeten (None = unbekannt)
    pub other_account: Option<bool>,
    pub accounts: crate::system::Accounts,
    pub win11: bool,
    pub build: u32,
    pub keyboard: KeyboardInfo,
    pub log: log::LogInfo,
    pub presets: Vec<presets::PresetInfo>,
    pub reboot_pending: bool,
}

pub fn read_state() -> SetupState {
    let ver = crate::winver::get_windows_version();
    let installed = appx::installed();
    let apps = match &installed {
        Ok(list) => AppsState { available: true, reason: String::new(), rows: appx::rows(list) },
        Err(e) => AppsState { available: false, reason: e.clone(), rows: Vec::new() },
    };
    let app_installer = installed.as_ref().ok().and_then(|l| appx::app_installer_version(l));
    let (cbs, wu) = crate::checks::windows::reboot_flags();
    let accounts = crate::system::accounts();
    SetupState {
        apps,
        winget: winget::info(app_installer),
        programs: winget::CURATED
            .iter()
            .map(|p| ProgramInfo {
                id: p.id.into(),
                name: p.name.into(),
                publisher: p.publisher.into(),
                summary: p.summary.into(),
                note: p.note.map(Into::into),
                group: p.group,
                link: p.link.map(Into::into),
                scope: p.scope,
            })
            .collect(),
        admin: crate::system::is_admin(),
        other_account: accounts.other(),
        accounts,
        win11: ver.is_win11,
        build: ver.build,
        keyboard: keyboard(),
        log: log::read_info(),
        presets: presets::list(),
        reboot_pending: cbs || wu,
    }
}

fn keyboard() -> KeyboardInfo {
    imp::keyboard()
}

#[cfg(windows)]
mod imp {
    use super::KeyboardInfo;
    use crate::winutil::{from_wide, wide};

    /// Aktuelles Tastaturlayout (nur Anzeige): KLID über GetKeyboardLayoutNameW, Sprache über
    /// LCIDToLocaleName + GetLocaleInfoEx, Layout-Name aus der Registry („Layout Text“).
    pub fn keyboard() -> KeyboardInfo {
        use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SLOCALIZEDDISPLAYNAME};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutNameW;
        let mut klid = [0u16; 9];
        // SAFETY: Puffer mit KL_NAMELENGTH (9) Zeichen laut Doku.
        if unsafe { GetKeyboardLayoutNameW(klid.as_mut_ptr()) } == 0 {
            return KeyboardInfo::default();
        }
        let id = from_wide(&klid);
        if id.len() != 8 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return KeyboardInfo::default();
        }
        let lang_id = u32::from_str_radix(&id[4..], 16).unwrap_or(0);
        let mut name = [0u16; 85];
        // SAFETY: Puffer mit angegebener Länge.
        let n = unsafe { LCIDToLocaleName(lang_id, name.as_mut_ptr(), name.len() as i32, 0) };
        let mut language = String::new();
        if n > 0 {
            let mut disp = [0u16; 128];
            // SAFETY: name ist nullterminiert, disp hat die angegebene Länge.
            let m = unsafe { GetLocaleInfoEx(name.as_ptr(), LOCALE_SLOCALIZEDDISPLAYNAME, disp.as_mut_ptr(), disp.len() as i32) };
            if m > 0 {
                language = from_wide(&disp);
            }
        }
        let _ = wide;
        let layout = crate::winreg::read_string(crate::winreg::Root::LocalMachine, &format!(r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts\{id}"), "Layout Text").ok().flatten().unwrap_or_default();
        KeyboardInfo { language: language.chars().take(80).collect(), layout: layout.chars().take(80).collect(), id }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::KeyboardInfo;
    pub fn keyboard() -> KeyboardInfo {
        KeyboardInfo::default()
    }
}

// ---------------------------------------------------------------------------
// Gespeicherter Plan, Anwenden (Windows)
// ---------------------------------------------------------------------------

const PLAN_TTL: Duration = Duration::from_secs(15 * 60);

struct Stored {
    plan: SetupPlan,
    perf_steps: Vec<Step>,
    created: Instant,
}

static PLAN: Mutex<Option<Stored>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn make_plan(req: SetupRequest) -> Result<SetupPlan, String> {
    if req.settings.is_empty() && req.apps.is_empty() && req.programs.is_empty() {
        return Err("Es ist nichts vorgemerkt.".into());
    }
    // Nur Einstellungen dieses Moduls (+ Windows-Extras) – nie Energie, Effekte oder Autostart
    for c in &req.settings {
        if !settings::allowed_in_setup(&c.id) {
            return Err(format!("Diese Einstellung gehört nicht ins Modul Einrichten: {}", appx::short(&c.id)));
        }
    }
    let state = perf::read_all(true);
    let wishes: Vec<(String, PerfValue)> = req.settings.iter().map(|c| (c.id.clone(), c.value.clone())).collect();
    let perf_steps = pplan::plan_steps(&state.settings, &wishes, Origin::User, perf::now_filetime())?;
    let installed = appx::installed();
    let winget = winget::info(None);
    let installed_ref: Result<&[appx::InstalledPkg], &str> = match &installed {
        Ok(v) => Ok(v.as_slice()),
        Err(e) => Err(e.as_str()),
    };
    let accounts = crate::system::accounts();
    let input = PlanInput { installed: installed_ref, winget: &winget, admin: state.caps.admin, accounts: &accounts };
    let steps = plan_setup(&perf_steps, &req, &input)?;
    let perf_notes = crate::perf::exec::plan_notes(&perf_steps, &state.caps, false, state.history.notice.as_deref());
    let notes = plan_notes(&steps, req.all_users, &perf_notes);
    let count = |k: StepKind| steps.iter().filter(|s| s.kind == k && s.action == Action::Change).count();
    let plan = SetupPlan {
        id: NEXT_ID.fetch_add(1, Ordering::SeqCst),
        settings_count: count(StepKind::Einstellung),
        apps_count: count(StepKind::AppEntfernen),
        programs_count: count(StepKind::ProgrammInstallieren),
        steps,
        notes,
        all_users: req.all_users,
        admin: state.caps.admin,
    };
    *PLAN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Stored { plan: plan.clone(), perf_steps, created: Instant::now() });
    Ok(plan)
}

/// Echte Hände: Windows.
struct RealHands<'a> {
    app: &'a tauri::AppHandle,
    owner: Option<String>,
    dir: Option<std::path::PathBuf>,
    log_error: Option<String>,
    label: String,
    snap_id: Option<String>,
}

impl Hands for RealHands<'_> {
    fn snapshot(&mut self) -> Result<String, String> {
        use crate::perf::snapshot::{self, Snapshot};
        let owner = self.owner.clone().ok_or("Gerät oder Benutzer lässt sich nicht erkennen")?;
        let dir = self.dir.clone().ok_or("Datenordner nicht verfügbar")?;
        // ALLE verwalteten Einstellungen – frisch gelesen, direkt vor dem Schreiben
        let states = perf::read_all(false).settings;
        let at = crate::checks::fmt::now_unix();
        let snap = Snapshot { id: snapshot::new_id(at), at, label: self.label.clone(), owner, items: snapshot::capture(&states), after: None };
        let id = snap.id.clone();
        snapshot::write_snapshot(&dir, snap)?;
        self.snap_id = Some(id.clone());
        Ok(id)
    }

    fn settings(&mut self, steps: &[Step], cancel: &AtomicBool) -> (Vec<OutcomeRow>, bool) {
        let mut io = crate::perf::exec::RealIo;
        let app = self.app;
        let mut progress = |done: usize, total: usize| {
            use tauri::Emitter;
            let _ = app.emit("setup-progress", serde_json::json!({ "group": 1, "done": done, "total": total, "label": "" }));
        };
        let (rows, c) = crate::perf::exec::execute(steps, &mut io, cancel, &mut progress);
        // Festhalten, was gesetzt wurde (Abweichungs-Erkennung in Leistung)
        if let (Some(dir), Some(id)) = (&self.dir, &self.snap_id) {
            let after: Vec<_> = rows.iter().filter(|r| r.result == Outcome::Changed).filter_map(|r| io.read(&r.id).map(|value| crate::perf::snapshot::SnapItem { id: r.id.clone(), value })).collect();
            let _ = crate::perf::snapshot::set_after(dir, id, after);
        }
        (rows, c)
    }

    fn remove_app(&mut self, id: &str, all_users: bool) -> (RowResult, String) {
        // Frisch auflösen (könnte inzwischen entfernt sein) – nur über die feste Liste
        let installed = match appx::installed() {
            Ok(l) => l,
            Err(e) => return (RowResult::Skipped, format!("Auf diesem System nicht verfügbar: {e}")),
        };
        let found = match appx::resolve(id, &installed) {
            Ok(f) => f,
            Err(e) => return (RowResult::Skipped, e),
        };
        if found.is_empty() {
            return (RowResult::AlreadyDone, "Ist nicht (mehr) installiert.".into());
        }
        if all_users && !crate::system::is_admin() {
            return (RowResult::Skipped, NOT_ADMIN.into());
        }
        let mut worst = (RowResult::Done, String::new());
        for p in found {
            let (k, why) = appx::remove(p, all_users);
            let r = match k {
                appx::RemoveKind::Done => RowResult::Done,
                appx::RemoveKind::AlreadyDone => RowResult::AlreadyDone,
                appx::RemoveKind::NeedsAdmin | appx::RemoveKind::Refused | appx::RemoveKind::Failed => RowResult::Failed,
            };
            if r == RowResult::Failed || worst.0 != RowResult::Failed && !why.is_empty() {
                worst = (r, why);
            }
        }
        worst
    }

    fn install(&mut self, id: &str, accept: bool) -> (RowResult, String, String) {
        let r = winget::install(id, accept);
        let res = match r.kind {
            winget::InstallKind::Installed => RowResult::Done,
            winget::InstallKind::AlreadyInstalled => RowResult::AlreadyDone,
            winget::InstallKind::RebootNeeded => RowResult::RebootNeeded,
            winget::InstallKind::Skipped => RowResult::Skipped,
            winget::InstallKind::Failed => RowResult::Failed,
        };
        (res, r.text, r.output)
    }

    fn log(&mut self, row: &SetupRow) {
        let (Some(owner), Some(dir)) = (&self.owner, &self.dir) else {
            self.log_error = Some("Gerät oder Datenordner nicht erkennbar – kein Protokoll.".into());
            return;
        };
        let e = log::entry(owner, crate::checks::fmt::now_unix(), row.kind, &row.label, &row.id, row.result, &row.reason);
        if let Err(err) = log::append(dir, vec![e]) {
            self.log_error = Some(err);
        }
    }

    fn progress(&mut self, group: u8, done: usize, total: usize, label: &str) {
        use tauri::Emitter;
        let _ = self.app.emit("setup-progress", serde_json::json!({ "group": group, "done": done, "total": total, "label": label }));
    }
}

pub fn apply(app: &tauri::AppHandle, plan_id: u64, ack: Ack) -> Result<SetupResult, String> {
    // Nie gleichzeitig mit „Leistung“ schreiben
    let _running = crate::perf::exec::APPLYING.try_lock().map_err(|_| "Es läuft schon eine Änderung.")?;
    let stored = PLAN.lock().unwrap_or_else(|e| e.into_inner()).take();
    let stored = match stored {
        Some(s) if s.plan.id == plan_id && s.created.elapsed() < PLAN_TTL => s,
        _ => return Err("Die Vorschau ist veraltet – bitte „Anwenden …“ erneut öffnen.".into()),
    };
    CANCEL.store(false, Ordering::SeqCst);
    let n = stored.plan.settings_count;
    let label = format!("Einrichten: {n} {} geändert", if n == 1 { "Einstellung" } else { "Einstellungen" });
    let mut hands = RealHands { app, owner: crate::perf::snapshot::this_owner(), dir: crate::paths::data_dir().ok(), log_error: None, label, snap_id: None };
    let mut result = run(&stored.plan.steps, &stored.perf_steps, stored.plan.all_users, ack, &mut hands, &CANCEL);
    result.log_error = hands.log_error.take();
    Ok(result)
}

// ---------------------------------------------------------------------------
// Befehle
// ---------------------------------------------------------------------------

/// Zustand lesen (Seite öffnen, F5, Bericht). Ändert nichts.
#[tauri::command]
pub async fn setup_state() -> Result<SetupState, String> {
    crate::blocking(|| Ok(read_state())).await
}

/// Vorschau fürs Sheet. Ändert nichts.
#[tauri::command]
pub async fn setup_plan(request: SetupRequest) -> Result<SetupPlan, String> {
    crate::blocking(move || make_plan(request)).await
}

/// Den zuletzt gezeigten Plan ausführen – das Frontend schickt nur dessen ID und die Häkchen.
#[tauri::command]
pub async fn setup_apply(app: tauri::AppHandle, plan_id: u64, ack: Ack) -> Result<SetupResult, String> {
    crate::blocking(move || apply(&app, plan_id, ack)).await
}

/// Nach dem laufenden Schritt anhalten.
#[tauri::command]
pub fn setup_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Windows Update: ausstehende Updates suchen (nur lesen, nur auf Klick).
#[tauri::command]
pub async fn setup_updates_search() -> Result<updates::UpdateResult, String> {
    crate::blocking(updates::search).await
}

#[tauri::command]
pub fn setup_updates_cancel() {
    updates::cancel();
}

/// Preset laden – zum VORMERKEN (führt nie etwas aus).
#[tauri::command]
pub async fn setup_preset_load(file: String) -> Result<presets::Preset, String> {
    crate::blocking(move || presets::load(&file)).await
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub preset: presets::PresetInfo,
    pub skipped: usize,
}

/// Preset-Datei wählen (Öffnen-Dialog), prüfen und in den Preset-Ordner kopieren. None = abgebrochen.
#[tauri::command]
pub async fn setup_preset_import(app: tauri::AppHandle) -> Result<Option<ImportResult>, String> {
    let owner = crate::report::owner_window_pub(&app);
    crate::blocking(move || {
        let Some(path) = crate::report::open_dialog(owner, "Preset importieren", "Sys-Conf-Preset (*.sysconf-preset.json)\0*.sysconf-preset.json\0JSON-Datei (*.json)\0*.json\0\0")? else {
            return Ok(None);
        };
        let (preset, skipped) = presets::import_from(&path)?;
        Ok(Some(ImportResult { preset, skipped }))
    })
    .await
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetSelection {
    #[serde(default)]
    pub settings: Vec<Change>,
    #[serde(default)]
    pub apps: Vec<String>,
    #[serde(default)]
    pub programs: Vec<String>,
}

/// Aktuell Vorgemerktes als Preset speichern. `overwrite` nur nach Rückfrage.
#[tauri::command]
pub async fn setup_preset_save(name: String, description: String, selection: PresetSelection, overwrite: bool) -> Result<presets::PresetInfo, String> {
    crate::blocking(move || {
        if name.trim().is_empty() {
            return Err("Bitte einen Namen eingeben.".into());
        }
        let settings: Vec<(String, PerfValue)> = selection.settings.iter().map(|c| (c.id.clone(), c.value.clone())).collect();
        let json = presets::to_json(&name, &description, &settings, &selection.apps, &selection.programs)?;
        presets::save(&name, &json, overwrite)
    })
    .await
}

// ---------------------------------------------------------------------------
// Tests: Planer und Ablauf
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf::{build_state, def, Caps, Read};

    fn pkg(name: &str) -> appx::InstalledPkg {
        appx::InstalledPkg { name: name.into(), full_name: format!("{name}_1_x64__8wekyb3d8bbwe"), family: format!("{name}_8wekyb3d8bbwe"), version: "1.0".into(), is_framework: false, system: false }
    }

    static ACC_SAME: crate::system::Accounts = crate::system::Accounts { user: String::new(), session_user: None };

    fn wg(available: bool) -> winget::WingetInfo {
        winget::WingetInfo { available, version: None, reason: String::new() }
    }

    fn caps(admin: bool) -> Caps {
        Caps { admin, build: 26100, win11: true, ..Caps::default() }
    }

    fn setting_steps(wishes: &[(&str, PerfValue)], c: &Caps) -> Vec<Step> {
        let states = vec![
            build_state(def("privacy.advertising_id").unwrap(), Read::Value(PerfValue::Bool(true)), c, None, vec![]),
            build_state(def("explorer.file_ext").unwrap(), Read::Value(PerfValue::Bool(false)), c, None, vec![]),
            build_state(def("privacy.tailored").unwrap(), Read::Value(PerfValue::Bool(true)), c, Some("Durch Richtlinie festgelegt".into()), vec![]),
        ];
        let w: Vec<(String, PerfValue)> = wishes.iter().map(|(i, v)| (i.to_string(), v.clone())).collect();
        pplan::plan_steps(&states, &w, Origin::User, 0).unwrap()
    }

    fn req(apps: &[&str], progs: &[(&str, bool)], all_users: bool) -> SetupRequest {
        SetupRequest { settings: vec![], apps: apps.iter().map(|s| s.to_string()).collect(), programs: progs.iter().map(|(i, p)| ProgramWish { id: i.to_string(), from_preset: *p }).collect(), all_users }
    }

    #[test]
    fn firefox_alias_im_plan() {
        let installed = vec![];
        let w = wg(true);
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: false, accounts: &ACC_SAME };
        // alte ID (z. B. aus einem alten Preset) → deutsche Ausgabe
        let steps = plan_setup(&[], &req(&[], &[("Mozilla.Firefox", true)], false), &input).unwrap();
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].id, "Mozilla.Firefox.de");
        assert!(!steps[0].custom, "Alias gilt als geprüftes Programm");
        // alte und neue ID zusammen = doppelt
        assert!(plan_setup(&[], &req(&[], &[("Mozilla.Firefox", true), ("Mozilla.Firefox.de", false)], false), &input).is_err());
    }

    #[test]
    fn hinweis_anderes_konto_nur_bei_pro_benutzer() {
        let installed = vec![];
        let w = wg(true);
        let other = crate::system::Accounts { user: "PC\\admin".into(), session_user: Some("PC\\muster".into()) };
        let same = crate::system::Accounts { user: "PC\\muster".into(), session_user: Some("PC\\muster".into()) };
        let progs = &[("MullvadVPN.MullvadBrowser", false), ("Google.Chrome", false)];
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: true, accounts: &other };
        let steps = plan_setup(&[], &req(&[], progs, false), &input).unwrap();
        assert!(steps[0].notes.iter().any(|n| n.contains("PC\\admin") && n.contains("PC\\muster")), "{:?}", steps[0].notes);
        assert!(!steps[1].notes.iter().any(|n| n.contains("Konto")), "Chrome installiert für alle Konten");
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: true, accounts: &same };
        let steps = plan_setup(&[], &req(&[], progs, false), &input).unwrap();
        assert!(!steps[0].notes.iter().any(|n| n.contains("angemeldet")));
        // ohne Adminrechte: winget läuft im angemeldeten Konto – kein Hinweis
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: false, accounts: &other };
        let steps = plan_setup(&[], &req(&[], progs, false), &input).unwrap();
        assert!(!steps[0].notes.iter().any(|n| n.contains("angemeldet")));
    }

    #[test]
    fn nichts_zu_tun() {
        let c = caps(true);
        let installed = vec![];
        let w = wg(true);
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: true, accounts: &ACC_SAME };
        let s = setting_steps(&[("privacy.advertising_id", PerfValue::Bool(true))], &c);
        let steps = plan_setup(&s, &req(&["solitaire"], &[], false), &input).unwrap();
        assert!(steps.iter().all(|x| x.action == Action::Same), "{steps:?}");
    }

    #[test]
    fn reihenfolge_der_gruppen_und_typen() {
        let c = caps(true);
        let installed = vec![pkg("Microsoft.BingNews"), pkg("Microsoft.MicrosoftSolitaireCollection")];
        let w = wg(true);
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: true, accounts: &ACC_SAME };
        let s = setting_steps(&[("explorer.file_ext", PerfValue::Bool(true)), ("privacy.advertising_id", PerfValue::Bool(false))], &c);
        // Apps in anderer Reihenfolge angefragt → Reihenfolge der festen Liste
        let steps = plan_setup(&s, &req(&["bing_news", "solitaire"], &[("VideoLAN.VLC", false), ("7zip.7zip", false)], false), &input).unwrap();
        let kinds: Vec<StepKind> = steps.iter().map(|x| x.kind).collect();
        assert_eq!(kinds, [StepKind::Einstellung, StepKind::Einstellung, StepKind::AppEntfernen, StepKind::AppEntfernen, StepKind::ProgrammInstallieren, StepKind::ProgrammInstallieren]);
        assert_eq!(steps[2].id, "solitaire");
        assert_eq!(steps[4].id, "VideoLAN.VLC", "Programme in gewünschter Reihenfolge");
        assert_eq!(steps[4].label, "VLC media player");
        assert!(steps[1].notes.iter().any(|n| n.contains("Explorer-Fenster")), "Wirkung der Explorer-Einstellung");
    }

    #[test]
    fn richtlinie_admin_und_fehlende_api() {
        let c = caps(false);
        let installed = vec![pkg("Microsoft.BingNews")];
        let w = wg(false);
        // Richtlinie (Einstellung gesperrt)
        let s = setting_steps(&[("privacy.tailored", PerfValue::Bool(false))], &c);
        assert_eq!(s[0].action, Action::Skip);
        // Für alle Konten ohne Admin → übersprungen
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: false, accounts: &ACC_SAME };
        let steps = plan_setup(&s, &req(&["bing_news"], &[("7zip.7zip", false)], true), &input).unwrap();
        let app = steps.iter().find(|x| x.kind == StepKind::AppEntfernen).unwrap();
        assert_eq!(app.action, Action::Skip);
        assert!(app.reason.contains("Adminrechten"));
        // Nur mein Konto ohne Admin → geht
        let steps = plan_setup(&[], &req(&["bing_news"], &[], false), &input).unwrap();
        assert_eq!(steps[0].action, Action::Change);
        // winget fehlt → Programm übersprungen
        let steps = plan_setup(&[], &req(&[], &[("7zip.7zip", false)], false), &input).unwrap();
        assert_eq!(steps[0].action, Action::Skip);
        assert!(steps[0].reason.contains("winget"));
        // PackageManager fehlt → App übersprungen mit Grund
        let input = PlanInput { installed: Err("API fehlt"), winget: &w, admin: true, accounts: &ACC_SAME };
        let steps = plan_setup(&[], &req(&["bing_news"], &[], false), &input).unwrap();
        assert_eq!(steps[0].action, Action::Skip);
        assert!(steps[0].reason.contains("API fehlt"));
    }

    #[test]
    fn whitelist_weist_ab() {
        let installed = vec![pkg("Microsoft.WindowsStore")];
        let w = wg(true);
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: true, accounts: &ACC_SAME };
        assert!(plan_setup(&[], &req(&["gibts_nicht"], &[], false), &input).is_err());
        assert!(plan_setup(&[], &req(&["Microsoft.WindowsStore"], &[], false), &input).is_err(), "Paketname statt ID");
        assert!(plan_setup(&[], &req(&["solitaire", "solitaire"], &[], false), &input).is_err());
        assert!(plan_setup(&[], &req(&[], &[("Vendor.Tool", false)], false), &input).is_err(), "nicht kuratiert, nicht aus Preset");
        assert!(plan_setup(&[], &req(&[], &[("7zip.7zip", false), ("7ZIP.7zip", false)], false), &input).is_err());
        // aus dem Preset: gültig → gekennzeichnet; ungültig → nie ausgeführt
        let steps = plan_setup(&[], &req(&[], &[("Vendor.Tool", true), ("cmd /c calc", true)], false), &input).unwrap();
        assert!(steps[0].custom);
        assert!(steps[0].publisher.contains("nicht von Sys-Conf geprüft"));
        assert_eq!(steps[1].action, Action::Skip);
        assert!(steps[1].reason.contains("Ungültige Paket-ID"));
        // Einstellungen anderer Module gehören nicht hierher
        assert!(!settings::allowed_in_setup("power.scheme"));
    }

    #[test]
    fn hinweise() {
        let installed = vec![pkg("Microsoft.BingNews")];
        let w = wg(true);
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: true, accounts: &ACC_SAME };
        let steps = plan_setup(&[], &req(&["bing_news"], &[("Vendor.Tool", true)], true), &input).unwrap();
        let n = plan_notes(&steps, true, &[]);
        assert!(n.iter().any(|x| x == NOTE_REPROVISION));
        assert!(n.iter().any(|x| x == NOTE_ALL_USERS));
        assert!(n.iter().any(|x| x.contains("aus dem Preset")));
        let n = plan_notes(&steps, false, &[]);
        assert!(n.iter().any(|x| x == NOTE_OWN_ACCOUNT));
        assert!(!n.iter().any(|x| x == NOTE_REPROVISION));
    }

    // --- Ablauf ---------------------------------------------------------------------------

    #[derive(Default)]
    struct Mem {
        snapshot_fails: bool,
        calls: Vec<String>,
        logged: Vec<String>,
        cancel_after: Option<usize>,
        cancel: Option<&'static AtomicBool>,
    }

    impl Hands for Mem {
        fn snapshot(&mut self) -> Result<String, String> {
            self.calls.push("snapshot".into());
            if self.snapshot_fails {
                Err("Platte voll".into())
            } else {
                Ok("snap1".into())
            }
        }
        fn settings(&mut self, steps: &[Step], _cancel: &AtomicBool) -> (Vec<OutcomeRow>, bool) {
            self.calls.push("settings".into());
            let rows = steps
                .iter()
                .map(|s| OutcomeRow {
                    id: s.id.clone(),
                    label: s.label.clone(),
                    group: s.group,
                    result: if s.action == Action::Change { Outcome::Changed } else { Outcome::Same },
                    reason: String::new(),
                    from_text: s.from_text.clone(),
                    to_text: s.to_text.clone(),
                    needs_admin: false,
                    relogin: false,
                    ui_group: None,
                })
                .collect();
            (rows, false)
        }
        fn remove_app(&mut self, id: &str, _all: bool) -> (RowResult, String) {
            self.calls.push(format!("remove:{id}"));
            self.tick();
            if id == "copilot" {
                (RowResult::Failed, "Windows hat das Entfernen abgelehnt.".into())
            } else {
                (RowResult::Done, String::new())
            }
        }
        fn install(&mut self, id: &str, accept: bool) -> (RowResult, String, String) {
            self.calls.push(format!("install:{id}:{accept}"));
            self.tick();
            (RowResult::Done, "Installiert.".into(), "ok".into())
        }
        fn log(&mut self, row: &SetupRow) {
            self.logged.push(format!("{}:{:?}", row.id, row.result));
        }
        fn progress(&mut self, _g: u8, _d: usize, _t: usize, _l: &str) {}
    }

    impl Mem {
        fn tick(&mut self) {
            if let (Some(n), Some(c)) = (self.cancel_after.as_mut(), self.cancel) {
                if *n <= 1 {
                    c.store(true, Ordering::SeqCst);
                }
                *n = n.saturating_sub(1);
            }
        }
    }

    fn full_plan() -> (Vec<SetupStep>, Vec<Step>) {
        let c = caps(true);
        let installed = vec![pkg("Microsoft.BingNews"), pkg("Microsoft.Copilot"), pkg("Microsoft.Getstarted")];
        let w = wg(true);
        let input = PlanInput { installed: Ok(&installed), winget: &w, admin: true, accounts: &ACC_SAME };
        let s = setting_steps(&[("explorer.file_ext", PerfValue::Bool(true))], &c);
        let steps = plan_setup(&s, &req(&["bing_news", "copilot", "tips"], &[("7zip.7zip", false), ("VideoLAN.VLC", false)], false), &input).unwrap();
        (steps, s)
    }

    #[test]
    fn ablauf_reihenfolge_und_snapshot_zuerst() {
        let (steps, s) = full_plan();
        let mut m = Mem::default();
        let cancel = AtomicBool::new(false);
        let r = run(&steps, &s, false, Ack { apps: true, programs: true, licenses: true }, &mut m, &cancel);
        assert_eq!(m.calls[0], "snapshot", "Snapshot zuerst");
        assert_eq!(m.calls[1], "settings");
        assert_eq!(&m.calls[2..5], ["remove:bing_news", "remove:tips", "remove:copilot"], "Reihenfolge der festen Liste");
        assert_eq!(&m.calls[5..], ["install:7zip.7zip:true", "install:VideoLAN.VLC:true"]);
        assert_eq!(r.snapshot_id, "snap1");
        assert_eq!(r.failed, 1, "Copilot: ehrliche Meldung, kein Absturz");
        assert_eq!(r.done, 5);
        assert_eq!(m.logged.len(), 6, "jeder ausgeführte Schritt im Protokoll");
    }

    #[test]
    fn ohne_haekchen_keine_gruppe_2_und_3() {
        let (steps, s) = full_plan();
        let mut m = Mem::default();
        let cancel = AtomicBool::new(false);
        let r = run(&steps, &s, false, Ack { apps: false, programs: true, licenses: false }, &mut m, &cancel);
        assert!(!m.calls.iter().any(|c| c.starts_with("remove") || c.starts_with("install")), "{:?}", m.calls);
        assert!(r.rows.iter().filter(|x| x.kind != StepKind::Einstellung).all(|x| x.result == RowResult::Skipped && x.reason == NOT_ACKED));
        // Programme brauchen beide Häkchen; Lizenz-Flag geht durch
        let mut m = Mem::default();
        run(&steps, &s, false, Ack { apps: false, programs: true, licenses: true }, &mut m, &cancel);
        assert!(m.calls.iter().any(|c| c == "install:7zip.7zip:true"));
    }

    #[test]
    fn snapshot_scheitert_keine_einstellung_aber_apps_laufen() {
        let (steps, s) = full_plan();
        let mut m = Mem { snapshot_fails: true, ..Default::default() };
        let cancel = AtomicBool::new(false);
        let r = run(&steps, &s, false, Ack { apps: true, programs: false, licenses: false }, &mut m, &cancel);
        assert!(!m.calls.contains(&"settings".to_string()), "nichts geschrieben");
        assert!(r.snapshot_error.is_some());
        assert!(r.rows.iter().filter(|x| x.kind == StepKind::Einstellung).all(|x| x.result == RowResult::Skipped && x.reason.contains("Sicherung nicht möglich")));
        assert!(m.calls.iter().any(|c| c == "remove:bing_news"), "Apps hängen nicht vom Snapshot ab");
    }

    #[test]
    fn anhalten_zwischen_zwei_schritten() {
        static CANCEL_T: AtomicBool = AtomicBool::new(false);
        CANCEL_T.store(false, Ordering::SeqCst);
        let (steps, s) = full_plan();
        let mut m = Mem { cancel_after: Some(2), cancel: Some(&CANCEL_T), ..Default::default() };
        let r = run(&steps, &s, false, Ack { apps: true, programs: true, licenses: true }, &mut m, &CANCEL_T);
        assert!(r.cancelled);
        assert_eq!(m.calls.iter().filter(|c| c.starts_with("remove") || c.starts_with("install")).count(), 2, "der laufende Schritt endet, dann ist Schluss");
        assert!(r.rows.iter().filter(|x| x.reason == STOPPED).count() >= 3);
    }

    #[test]
    fn nur_einstellungen_ohne_aenderung_kein_snapshot() {
        let c = caps(true);
        let s = setting_steps(&[("explorer.file_ext", PerfValue::Bool(false))], &c);
        let mut m = Mem::default();
        let cancel = AtomicBool::new(false);
        let r = run(&s.iter().map(setting_step).collect::<Vec<_>>(), &s, false, Ack::default(), &mut m, &cancel);
        assert!(m.calls.is_empty(), "nichts zu tun → keine Sicherung");
        assert_eq!(r.rows[0].result, RowResult::AlreadyDone);
    }
}
