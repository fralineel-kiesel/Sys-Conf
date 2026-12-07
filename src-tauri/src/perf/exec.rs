//! Ausführen: der **einzige Schreibweg** für Modi, Einzelschalter und Wiederherstellen.
//!
//! Ablauf von „Anwenden“ (verbindlich):
//! 1. Alle verwalteten Einstellungen lesen und als Snapshot sichern (atomar, zurückgelesen).
//!    Klappt das nicht → **nichts ändern** („Sicherung nicht möglich, nichts verändert“).
//! 2. Erst jetzt die geplanten Schritte einzeln schreiben – vor jedem Schritt: abgebrochen?
//!    Hat sich der Wert seit der Vorschau verändert? Danach zurücklesen.
//! 3. Ergebnis je Einstellung: geändert / unverändert / übersprungen (Grund) / fehlgeschlagen (Grund).
//!
//! Das Frontend schickt beim Anwenden nur die Plan-ID: ausgeführt wird genau die Liste, die das
//! Sheet gezeigt hat. Die App darf dabei jederzeit beendet werden – der Snapshot liegt schon.

use super::modes::BATTERY_WARNING;
use super::plan::{self, Action, Origin, Plan, PlanRequest, Step};
use super::snapshot::{self, SnapItem, Snapshot};
use super::{power, startup, Group, PerfValue};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Vorschau gilt so lange (danach neu öffnen).
const PLAN_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_CHANGES: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Changed,
    Same,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeRow {
    pub id: String,
    pub label: String,
    pub group: Group,
    pub result: Outcome,
    pub reason: String,
    pub from_text: String,
    pub to_text: String,
    /// Mit Adminrechten ginge es
    pub needs_admin: bool,
    pub relogin: bool,
    pub ui_group: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    /// leer = nichts geändert, keine Sicherung nötig
    pub snapshot_id: String,
    pub label: String,
    pub rows: Vec<OutcomeRow>,
    pub cancelled: bool,
    pub changed: usize,
    pub failed: usize,
    pub needs_admin: bool,
    pub relogin: bool,
}

/// Lesen/Schreiben – in Tests durch einen Speicher ersetzt.
pub trait Io {
    fn read(&mut self, id: &str) -> Option<PerfValue>;
    fn write(&mut self, id: &str, v: &PerfValue) -> Result<(), String>;
}

fn row(s: &Step, result: Outcome, reason: impl Into<String>) -> OutcomeRow {
    let reason = reason.into();
    OutcomeRow {
        id: s.id.clone(),
        label: s.label.clone(),
        group: s.group,
        result,
        needs_admin: reason.contains("Adminrechte"),
        reason,
        from_text: s.from_text.clone(),
        to_text: s.to_text.clone(),
        relogin: result == Outcome::Changed && s.notes.iter().any(|n| n == plan::RELOGIN_NOTE),
        ui_group: s.ui_group.clone(),
    }
}

/// Schritte ausführen (Snapshot muss vorher geschrieben sein!).
pub fn execute(steps: &[Step], io: &mut dyn Io, cancel: &AtomicBool, progress: &mut dyn FnMut(usize, usize)) -> (Vec<OutcomeRow>, bool) {
    let total = steps.iter().filter(|s| s.action == Action::Change).count();
    let mut done = 0;
    let mut cancelled = false;
    let mut rows = Vec::new();
    for s in steps {
        match s.action {
            Action::Same => rows.push(row(s, Outcome::Same, "")),
            Action::Skip => rows.push(row(s, Outcome::Skipped, s.reason.clone())),
            Action::Change => {
                // Abbrechen zwischen zwei Einstellungen
                if cancelled || cancel.load(Ordering::SeqCst) {
                    cancelled = true;
                    rows.push(row(s, Outcome::Skipped, "Abgebrochen – nicht angewendet."));
                    continue;
                }
                if io.read(&s.id) != s.from {
                    rows.push(row(s, Outcome::Skipped, "Wurde seit der Vorschau verändert – nicht angewendet."));
                } else if let Err(e) = io.write(&s.id, &s.to) {
                    let reason = if e.contains("Zugriff verweigert") { format!("{e} Vermutlich nur mit Adminrechten möglich.") } else { e };
                    rows.push(row(s, Outcome::Failed, reason));
                } else if io.read(&s.id).as_ref() != Some(&s.to) {
                    // Zurücklesen: stimmt der Wert nicht, gilt das nicht als Erfolg
                    rows.push(row(s, Outcome::Failed, "Nicht angewendet: Der Wert ist danach nicht wie gewünscht (vermutlich Richtlinie oder Windows-Schutz)."));
                } else {
                    rows.push(row(s, Outcome::Changed, ""));
                }
                done += 1;
                progress(done, total);
            }
        }
    }
    (rows, cancelled)
}

/// Snapshot zuerst, dann ausführen. Err = nichts geändert.
pub fn run(plan: &Plan, write_snapshot: impl FnOnce() -> Result<String, String>, io: &mut dyn Io, cancel: &AtomicBool, progress: &mut dyn FnMut(usize, usize)) -> Result<ApplyResult, String> {
    let snapshot_id = if plan.changes > 0 { write_snapshot().map_err(|e| format!("Sicherung nicht möglich, nichts verändert. ({e})"))? } else { String::new() };
    let (rows, cancelled) = execute(&plan.steps, io, cancel, progress);
    let changed = rows.iter().filter(|r| r.result == Outcome::Changed).count();
    let failed = rows.iter().filter(|r| r.result == Outcome::Failed).count();
    Ok(ApplyResult {
        snapshot_id,
        label: plan.label.clone(),
        needs_admin: rows.iter().any(|r| r.needs_admin && r.result != Outcome::Changed),
        relogin: rows.iter().any(|r| r.relogin),
        rows,
        cancelled,
        changed,
        failed,
    })
}

// ---------------------------------------------------------------------------
// Gespeicherter Plan, Abbrechen
// ---------------------------------------------------------------------------

struct Stored {
    plan: Plan,
    created: Instant,
}

static PLAN: Mutex<Option<Stored>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static CANCEL: AtomicBool = AtomicBool::new(false);
/// Nur ein Schreibvorgang gleichzeitig – auch das Modul Einrichten (Etappe 5) nimmt dieses Schloss.
pub(crate) static APPLYING: Mutex<()> = Mutex::new(());

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Hinweise oben im Sheet.
pub fn plan_notes(steps: &[Step], caps: &super::Caps, mode_request: bool, history_notice: Option<&str>) -> Vec<String> {
    let mut notes = Vec::new();
    let changes: Vec<&Step> = steps.iter().filter(|s| s.action == Action::Change).collect();
    if let Some(n) = history_notice {
        notes.push(n.to_string());
    }
    if mode_request && !caps.power_mode {
        notes.push("Auf diesem System gibt es den Windows-Energiemodus nicht – stattdessen wird der Energiesparplan umgestellt.".into());
    }
    let mode_change = changes.iter().any(|s| s.id.starts_with("power.mode."));
    if mode_change && !caps.balanced_active && !changes.iter().any(|s| s.id == "power.scheme" && s.to == PerfValue::Guid(power::SCHEME_BALANCED.into())) {
        notes.push("Der Energiemodus wirkt laut Microsoft nur mit dem Energiesparplan „Ausgewogen“ – gerade ist ein anderer Plan aktiv.".into());
    }
    if caps.battery && changes.iter().any(|s| s.id.starts_with("power.mode.") && s.to == PerfValue::Guid(power::MODE_PERFORMANCE.into())) {
        notes.push(BATTERY_WARNING.into());
    }
    if changes.iter().any(|s| s.notes.iter().any(|n| n == plan::RELOGIN_NOTE)) {
        notes.push("Manches wirkt erst nach erneuter Anmeldung. Sys-Conf meldet nie ab und startet den Explorer nicht neu.".into());
    }
    let admin_skips = steps.iter().filter(|s| s.action == Action::Skip && s.reason.contains("Adminrechte")).count();
    if admin_skips > 0 {
        notes.push(format!("{admin_skips} {} braucht Adminrechte und wird übersprungen.", if admin_skips == 1 { "Einstellung" } else { "Einstellungen" }));
    }
    notes
}

/// Beschriftung beim Wiederherstellen – gekürzt, damit „Wiederherstellen einer Wiederherstellung“
/// nicht immer länger wird (der Snapshot würde sonst die Längenprüfung nicht bestehen).
pub fn restore_label(label: &str, at: i64) -> String {
    let base = label.strip_prefix("Wiederherstellen: ").unwrap_or(label);
    let base: String = if base.chars().count() > 100 { base.chars().take(99).chain(std::iter::once('…')).collect() } else { base.to_string() };
    format!("Wiederherstellen: {base} vom {}", crate::checks::fmt::date(at))
}

pub fn make_plan(req: PlanRequest) -> Result<Plan, String> {
    let state = super::read_all(true);
    let (wishes, origin, label, restore) = if let Some(sid) = &req.restore {
        let owner = snapshot::this_owner().ok_or("Gerät oder Benutzer lässt sich nicht erkennen.")?;
        let dir = snapshot::data_dir()?;
        let snapshot::Loaded::Ok(file) = snapshot::load(&dir) else { return Err("Der Verlauf ist nicht lesbar.".into()) };
        // Nur eigene Snapshots – nie den eines anderen PCs oder Benutzers
        let snap = snapshot::find(&file, &owner, sid).ok_or("Diese Sicherung gibt es nicht (oder sie stammt von einem anderen PC).")?;
        let wishes: Vec<(String, PerfValue)> = snap.items.iter().map(|i| (i.id.clone(), i.value.clone())).collect();
        let label = restore_label(&snap.label, snap.at);
        (wishes, Origin::Restore, label, true)
    } else {
        if req.changes.is_empty() {
            return Err("Es ist nichts vorgemerkt.".into());
        }
        if req.changes.len() > MAX_CHANGES {
            return Err("Zu viele Änderungen auf einmal.".into());
        }
        (req.changes.iter().map(|c| (c.id.clone(), c.value.clone())).collect(), Origin::User, String::new(), false)
    };
    let steps = plan::plan_steps(&state.settings, &wishes, origin, super::now_filetime())?;
    let label = if restore { label } else { plan::label(&steps, req.mode) };
    let notes = plan_notes(&steps, &state.caps, req.mode.is_some(), state.history.notice.as_deref());
    let changes = steps.iter().filter(|s| s.action == Action::Change).count();
    let plan = Plan { id: NEXT_ID.fetch_add(1, Ordering::SeqCst), label, restore, steps, notes, changes };
    *PLAN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Stored { plan: plan.clone(), created: Instant::now() });
    Ok(plan)
}

/// Lesen/Schreiben über die Whitelist (Windows).
pub(crate) struct RealIo;

impl Io for RealIo {
    fn read(&mut self, id: &str) -> Option<PerfValue> {
        if let Some((src, name)) = startup::parse_id(id) {
            return startup::read_raw(src, name).ok();
        }
        let d = super::def(id)?;
        // Energie immer frisch lesen (der aktive Plan kann sich gerade geändert haben)
        let info = if d.group == Group::Power { super::store::power_info() } else { power::PowerInfo::default() };
        match super::store::read(d, &info) {
            super::Read::Value(v) => Some(v),
            _ => None,
        }
    }

    fn write(&mut self, id: &str, v: &PerfValue) -> Result<(), String> {
        if let Some((src, name)) = startup::parse_id(id) {
            return startup::write_raw(src, name, v);
        }
        let d = super::def(id).ok_or("Unbekannte Einstellung.")?;
        super::store::write(d, v)
    }
}

pub fn apply(app: &tauri::AppHandle, plan_id: u64) -> Result<ApplyResult, String> {
    use tauri::Emitter;
    let _running = APPLYING.try_lock().map_err(|_| "Es läuft schon eine Änderung.")?;
    let stored = PLAN.lock().unwrap_or_else(|e| e.into_inner()).take();
    let plan = match stored {
        Some(s) if s.plan.id == plan_id && s.created.elapsed() < PLAN_TTL => s.plan,
        _ => return Err("Die Vorschau ist veraltet – bitte „Anwenden …“ erneut öffnen.".into()),
    };
    CANCEL.store(false, Ordering::SeqCst);
    let dir = snapshot::data_dir();
    let snap_dir = dir.clone();
    let label = plan.label.clone();
    let write_snapshot = move || -> Result<String, String> {
        let owner = snapshot::this_owner().ok_or("Gerät oder Benutzer lässt sich nicht erkennen")?;
        let dir = snap_dir?;
        // ALLE verwalteten Einstellungen sichern – frisch gelesen, direkt vor dem Schreiben
        let states = super::read_all(false).settings;
        let at = crate::checks::fmt::now_unix();
        let snap = Snapshot { id: snapshot::new_id(at), at, label, owner, items: snapshot::capture(&states), after: None };
        let id = snap.id.clone();
        snapshot::write_snapshot(&dir, snap)?;
        Ok(id)
    };
    let mut io = RealIo;
    let mut progress = |done: usize, total: usize| {
        let _ = app.emit("perf-progress", serde_json::json!({ "done": done, "total": total }));
    };
    let result = run(&plan, write_snapshot, &mut io, &CANCEL, &mut progress)?;
    // Festhalten, was Sys-Conf gesetzt hat (Abweichungs-Erkennung) – Fehler hier sind harmlos
    if !result.snapshot_id.is_empty() {
        let after: Vec<SnapItem> = result.rows.iter().filter(|r| r.result == Outcome::Changed).filter_map(|r| io.read(&r.id).map(|value| SnapItem { id: r.id.clone(), value })).collect();
        if let Ok(d) = dir {
            let _ = snapshot::set_after(&d, &result.snapshot_id, after);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Speicher statt Windows. `block` = Werte, die Windows „zurückdreht“ (Richtlinie/Schutz).
    #[derive(Default)]
    struct Mem {
        values: HashMap<String, PerfValue>,
        writes: Vec<String>,
        block: Vec<String>,
        deny: Vec<String>,
    }

    impl Io for Mem {
        fn read(&mut self, id: &str) -> Option<PerfValue> {
            self.values.get(id).cloned()
        }
        fn write(&mut self, id: &str, v: &PerfValue) -> Result<(), String> {
            if self.deny.iter().any(|d| d == id) {
                return Err("Zugriff verweigert (Fehler 5).".into());
            }
            self.writes.push(id.into());
            if !self.block.iter().any(|b| b == id) {
                self.values.insert(id.into(), v.clone());
            }
            Ok(())
        }
    }

    fn step(id: &str, from: PerfValue, to: PerfValue, action: Action) -> Step {
        Step {
            id: id.into(),
            label: id.into(),
            group: Group::Visual,
            from: Some(from),
            to,
            from_text: "an".into(),
            to_text: "aus".into(),
            action,
            reason: if action == Action::Skip { "Braucht Adminrechte.".into() } else { String::new() },
            notes: vec![],
            admin: false,
            ui_group: None,
        }
    }

    fn plan(steps: Vec<Step>) -> Plan {
        let changes = steps.iter().filter(|s| s.action == Action::Change).count();
        Plan { id: 1, label: "Test".into(), restore: false, steps, notes: vec![], changes }
    }

    fn mem(pairs: &[(&str, PerfValue)]) -> Mem {
        Mem { values: pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(), ..Default::default() }
    }

    const T: PerfValue = PerfValue::Bool(true);
    const F: PerfValue = PerfValue::Bool(false);

    #[test]
    fn snapshot_nicht_schreibbar_keine_aenderung() {
        let mut io = mem(&[("a", T)]);
        let p = plan(vec![step("a", T, F, Action::Change)]);
        let r = run(&p, || Err("Datenträger voll".into()), &mut io, &AtomicBool::new(false), &mut |_, _| {});
        let e = r.unwrap_err();
        assert!(e.contains("nichts verändert"));
        assert!(io.writes.is_empty(), "kein einziger Schreibzugriff");
        assert_eq!(io.values["a"], T);
    }

    #[test]
    fn snapshot_vor_dem_ersten_schreiben() {
        use std::cell::Cell;
        let order = Cell::new(0);
        let mut io = mem(&[("a", T)]);
        let p = plan(vec![step("a", T, F, Action::Change)]);
        let r = run(
            &p,
            || {
                order.set(1);
                Ok("snap-1".into())
            },
            &mut io,
            &AtomicBool::new(false),
            &mut |_, _| assert_eq!(order.get(), 1, "Snapshot liegt schon"),
        )
        .unwrap();
        assert_eq!(r.snapshot_id, "snap-1");
        assert_eq!(r.changed, 1);
        assert_eq!(io.values["a"], F);
    }

    #[test]
    fn nichts_zu_tun_ohne_snapshot() {
        let mut io = mem(&[("a", T)]);
        let p = plan(vec![step("a", T, T, Action::Same)]);
        let r = run(&p, || panic!("kein Snapshot nötig"), &mut io, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        assert!(r.snapshot_id.is_empty());
        assert_eq!(r.rows[0].result, Outcome::Same);
    }

    #[test]
    fn zuruecklesen_mit_abweichung() {
        let mut io = mem(&[("a", T), ("b", T)]);
        io.block.push("a".into()); // Windows dreht den Wert zurück
        let p = plan(vec![step("a", T, F, Action::Change), step("b", T, F, Action::Change)]);
        let r = run(&p, || Ok("s".into()), &mut io, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        assert_eq!(r.rows[0].result, Outcome::Failed, "nicht als Erfolg gezählt");
        assert!(r.rows[0].reason.contains("nicht wie gewünscht"));
        assert_eq!(r.rows[1].result, Outcome::Changed, "Teilerfolg ist normal");
        assert_eq!((r.changed, r.failed), (1, 1));
    }

    #[test]
    fn zugriff_verweigert_und_uebersprungen() {
        let mut io = mem(&[("a", T), ("b", T)]);
        io.deny.push("a".into());
        let p = plan(vec![step("a", T, F, Action::Change), step("b", T, F, Action::Skip)]);
        let r = run(&p, || Ok("s".into()), &mut io, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        assert_eq!(r.rows[0].result, Outcome::Failed);
        assert!(r.rows[0].needs_admin);
        assert_eq!(r.rows[1].result, Outcome::Skipped);
        assert!(r.needs_admin, "Neustart als Administrator anbieten");
    }

    #[test]
    fn veraendert_seit_vorschau() {
        let mut io = mem(&[("a", F)]);
        let p = plan(vec![step("a", T, F, Action::Change)]);
        let r = run(&p, || Ok("s".into()), &mut io, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        assert_eq!(r.rows[0].result, Outcome::Skipped);
        assert!(io.writes.is_empty());
    }

    #[test]
    fn abbrechen_zwischen_zwei_einstellungen() {
        let cancel = AtomicBool::new(false);
        let mut io = mem(&[("a", T), ("b", T), ("c", T)]);
        let p = plan(vec![step("a", T, F, Action::Change), step("b", T, F, Action::Change), step("c", T, F, Action::Change)]);
        let r = run(&p, || Ok("s".into()), &mut io, &cancel, &mut |done, _| {
            if done == 1 {
                cancel.store(true, Ordering::SeqCst);
            }
        })
        .unwrap();
        assert!(r.cancelled);
        assert_eq!(io.writes, vec!["a".to_string()], "nach dem Abbrechen wird nichts mehr geschrieben");
        assert_eq!(r.rows[1].result, Outcome::Skipped);
        assert_eq!(r.rows[2].result, Outcome::Skipped);
    }

    #[test]
    fn beschriftung_waechst_nicht() {
        let mut l = "Modus Leistung angewendet".to_string();
        for _ in 0..20 {
            l = restore_label(&l, 1_796_630_460);
        }
        assert!(l.chars().count() <= 160, "bleibt gültig für snapshot::valid");
        assert!(l.starts_with("Wiederherstellen: "));
        assert_eq!(l.matches("Wiederherstellen").count(), 1);
    }

    #[test]
    fn hinweise_im_sheet() {
        let caps = super::super::Caps { battery: true, power_mode: true, balanced_active: false, ..Default::default() };
        let mut s = step("power.mode.dc", PerfValue::Guid(power::MODE_BALANCED.into()), PerfValue::Guid(power::MODE_PERFORMANCE.into()), Action::Change);
        s.group = Group::Power;
        let n = plan_notes(&[s.clone()], &caps, true, None);
        assert!(n.iter().any(|x| x == BATTERY_WARNING));
        assert!(n.iter().any(|x| x.contains("nur mit dem Energiesparplan")));
        let n = plan_notes(&[s], &super::super::Caps { battery: false, power_mode: true, balanced_active: true, ..Default::default() }, true, None);
        assert!(n.is_empty(), "Desktop ohne Akku: keine Akku-Warnung");
    }
}
