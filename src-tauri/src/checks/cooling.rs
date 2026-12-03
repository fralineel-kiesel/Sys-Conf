//! Kühlungs-Check (Etappe 3): kurze Volllast auf der CPU, dabei Temperatur und Takt beobachten.
//!
//! **Nie Teil von „Prüfung starten“, nie automatisch.** Nur auf ausdrücklichen Klick.
//!
//! Ablauf: 10 s Ruhe (Ausgangswert) → Last (1, 3 oder 5 min) → 30 s Abkühlen.
//!
//! Sicherheitsregeln (verbindlich, siehe CLAUDE.md):
//! * Ein Rechen-Thread pro logischem Prozessor, Priorität „niedriger als normal“, kein Crate.
//! * **Jeder Last-Thread kennt seine eigene Endzeit** und prüft zusätzlich ein Stopp-Flag –
//!   selbst wenn alles andere hängt, hört die Last spätestens zur Endzeit auf.
//! * Watchdog: fragt das Frontend 5 s lang nicht nach (`cooling_poll`), wird sofort gestoppt.
//! * Sofort-Stopp bei: Abbrechen · Modulwechsel, Kompaktmodus, Minimieren, App schliessen
//!   (Frontend bzw. `RunEvent::Exit`) · Temperatur 3× hintereinander nicht lesbar · Temperatur-
//!   grenze 10 s lang erreicht (Intel TjMax − 2 °C, AMD 98 °C) · Energiesparen/Ruhezustand.
//! * Nur eine Instanz gleichzeitig; die Grafikkarte wird nicht belastet.
//!
//! Die Bewertung (`evaluate`) ist eine reine Funktion mit Tests. Ein vom Benutzer abgebrochener
//! Lauf wird nicht bewertet.

use super::{Status, IT_HINT};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Konstanten
// ---------------------------------------------------------------------------

pub const BASELINE_SECS: u64 = 10;
pub const COOLDOWN_SECS: u64 = 30;
/// Erlaubte Last-Dauern in Minuten (Standard 1).
pub const DURATIONS_MIN: [u32; 3] = [1, 3, 5];
pub const SAMPLE_MS: u64 = 1000;
/// Kein `cooling_poll` vom Frontend seit so vielen Sekunden → Stopp.
pub const WATCHDOG_SECS: u64 = 5;
/// Temperatur so oft hintereinander nicht lesbar → Stopp.
pub const MAX_READ_FAILS: u32 = 3;
/// Temperaturgrenze so lange am Stück erreicht → Stopp.
pub const LIMIT_HOLD_SECS: u64 = 10;
/// Intel: Grenze = TjMax − 2 °C. AMD: feste 98 °C.
pub const INTEL_LIMIT_BELOW_TJMAX: f32 = 2.0;
pub const AMD_LIMIT_C: f32 = 98.0;
/// Bewertung: unter 90 °C Höchstwert = gut (gleich wie `CPU_HOT_C` in temps.rs).
pub const GOOD_MAX_C: f32 = crate::temps::CPU_HOT_C;
/// Intel: Drosselung in weniger als 5 % der Messungen = gut, über 50 % = Problem.
pub const THROTTLE_GOOD_MAX: f64 = 0.05;
pub const THROTTLE_PROBLEM_MIN: f64 = 0.5;
/// Lücke zwischen zwei Messungen grösser als das → der PC hat geschlafen oder hing → Stopp.
pub const MAX_TICK_GAP_SECS: u64 = 5;

pub fn limit_for(vendor: &str, tjmax: Option<f32>) -> f32 {
    match vendor {
        "intel" => tjmax.unwrap_or(crate::cpu_temp::TJMAX_FALLBACK) - INTEL_LIMIT_BELOW_TJMAX,
        _ => AMD_LIMIT_C,
    }
}

// ---------------------------------------------------------------------------
// Daten
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Baseline,
    Load,
    Cooldown,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// ms seit Start
    pub t: u64,
    pub phase: Phase,
    pub temp: Option<f32>,
    pub clock: Option<f32>,
    pub throttling: Option<bool>,
}

/// Warum der Lauf endete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum End {
    /// regulär fertig
    Done,
    /// Temperaturgrenze erreicht (wird bewertet: Problem)
    Limit,
    /// Benutzer hat abgebrochen
    User,
    /// Seite nicht mehr sichtbar (Modulwechsel, Kompaktmodus, minimiert)
    Hidden,
    /// App wird geschlossen
    Closing,
    /// Frontend hat sich nicht mehr gemeldet
    Watchdog,
    /// Temperatur mehrmals nicht lesbar
    ReadFailed,
    /// Energiesparen/Ruhezustand erkannt
    Sleep,
}

impl End {
    pub fn text(self) -> &'static str {
        match self {
            End::Done => "fertig",
            End::Limit => "Abgebrochen: Die Temperaturgrenze wurde 10 Sekunden lang erreicht.",
            End::User => "Abgebrochen – nicht bewertet.",
            End::Hidden => "Abgebrochen, weil die Seite nicht mehr sichtbar war – nicht bewertet.",
            End::Closing => "Abgebrochen, weil Sys-Conf beendet wurde.",
            End::Watchdog => "Abgebrochen, weil die Oberfläche nicht mehr reagiert hat – nicht bewertet.",
            End::ReadFailed => "Abgebrochen: Die CPU-Temperatur war mehrmals nicht lesbar – nicht bewertet.",
            End::Sleep => "Abgebrochen: Energiesparen oder Ruhezustand erkannt – nicht bewertet.",
        }
    }
}

/// Ergebnis (wird gespeichert, gebunden an das Gerät – siehe store.rs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoolingResult {
    /// Unix-Sekunden
    pub at: i64,
    pub minutes: u32,
    pub vendor: String,
    pub status: Status,
    /// „gut“, „warm“ … kurzes Urteil
    pub verdict: String,
    pub explain: String,
    #[serde(default)]
    pub steps: Vec<String>,
    pub end: End,
    pub baseline: Option<f32>,
    pub max: Option<f32>,
    pub mean_load: Option<f32>,
    pub clock_start: Option<f32>,
    pub clock_end: Option<f32>,
    pub after_cooldown: Option<f32>,
    /// Anteil der Messungen unter Last mit Drosselung (nur Intel)
    pub throttle_share: Option<f64>,
    pub limit: f32,
    pub on_battery: bool,
}

fn mean(v: &[f32]) -> Option<f32> {
    (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

/// Ein Lauf bewerten (rein). Nicht bewertete Abbrüche → Status „nicht prüfbar“.
pub fn evaluate(samples: &[Sample], vendor: &str, limit: f32, end: End, minutes: u32, on_battery: bool, at: i64) -> CoolingResult {
    let temps = |p: Phase| samples.iter().filter(|s| s.phase == p).filter_map(|s| s.temp).collect::<Vec<f32>>();
    let load: Vec<&Sample> = samples.iter().filter(|s| s.phase == Phase::Load).collect();
    let load_temps = temps(Phase::Load);
    let baseline = mean(&temps(Phase::Baseline)).map(round1);
    let max = load_temps.iter().copied().fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.max(t))));
    let clocks: Vec<f32> = load.iter().filter_map(|s| s.clock).collect();
    // Takt zu Beginn/Ende: Mittel der ersten bzw. letzten 5 Messungen unter Last
    let clock_start = mean(&clocks[..clocks.len().min(5)]).map(|c| c.round());
    let clock_end = mean(&clocks[clocks.len().saturating_sub(5)..]).map(|c| c.round());
    let cool = temps(Phase::Cooldown);
    let after_cooldown = cool.last().copied().map(round1);
    let thr: Vec<bool> = load.iter().filter_map(|s| s.throttling).collect();
    let throttle_share = (vendor == "intel" && !thr.is_empty()).then(|| thr.iter().filter(|b| **b).count() as f64 / thr.len() as f64);

    let battery = if on_battery { " Achtung: Das Gerät lief im Akkubetrieb – das Ergebnis kann dadurch verfälscht sein." } else { "" };
    let clock_note = " Ein sinkender Takt allein ist kein Beweis für Überhitzung (Energiesparregeln senken ihn auch).";
    let steps_warm = vec![
        "Lüftungsschlitze prüfen und Staub entfernen (lassen).".to_string(),
        "Gerät auf eine harte, ebene Unterlage stellen – nicht aufs Bett oder Sofa.".to_string(),
        "Bleibt es heiss: Reinigung oder neue Wärmeleitpaste durch die IT bzw. Fachleute.".to_string(),
        IT_HINT.to_string(),
    ];

    let (status, verdict, explain, steps) = match end {
        End::Done | End::Limit if load_temps.is_empty() => (Status::Unknown, "nicht bewertet".to_string(), "Unter Last kam keine gültige Messung zustande.".to_string(), vec![]),
        End::Limit => (
            Status::Problem,
            "zu heiss".to_string(),
            format!("Die CPU hat die Temperaturgrenze von {} °C erreicht – Sys-Conf hat die Last sofort beendet. Die Kühlung reicht für Dauerlast nicht aus.{battery}", limit.round()),
            steps_warm.clone(),
        ),
        End::Done => {
            let m = max.unwrap_or(0.0);
            let share = throttle_share.unwrap_or(0.0);
            let (status, verdict) = if vendor == "intel" {
                if share > THROTTLE_PROBLEM_MIN {
                    (Status::Problem, "drosselt stark")
                } else if m.round() < GOOD_MAX_C && share < THROTTLE_GOOD_MAX {
                    (Status::Good, "gut")
                } else {
                    (Status::Hint, "warm")
                }
            } else if m.round() < GOOD_MAX_C {
                (Status::Good, "gut")
            } else {
                (Status::Hint, "warm")
            };
            let thr_txt = match throttle_share {
                Some(s) if s > 0.0 => format!(" Die CPU hat in {} % der Messungen wegen Temperatur gedrosselt.", (s * 100.0).round()),
                _ => String::new(),
            };
            let explain = match status {
                Status::Good => format!("Die Kühlung schafft die Volllast: höchstens {} °C.{thr_txt}{clock_note}{battery}", m.round()),
                _ => format!(
                    "Unter Volllast wurde es mit bis zu {} °C heiss.{thr_txt} Dünne Notebooks laufen bauartbedingt oft nahe an der Grenze – häufen sich Leistungseinbrüche, lohnt sich eine Reinigung.{clock_note}{battery}",
                    m.round()
                ),
            };
            let steps = if status == Status::Good { vec![] } else { steps_warm };
            (status, verdict.to_string(), explain, steps)
        }
        other => (Status::Unknown, "nicht bewertet".to_string(), other.text().to_string(), vec![]),
    };
    CoolingResult {
        at,
        minutes,
        vendor: vendor.into(),
        status,
        verdict,
        explain,
        steps,
        end,
        baseline,
        max: max.map(round1),
        mean_load: mean(&load_temps).map(round1),
        clock_start,
        clock_end,
        after_cooldown,
        throttle_share,
        limit,
        on_battery,
    }
}

// ---------------------------------------------------------------------------
// Abbruchregeln (rein, getestet)
// ---------------------------------------------------------------------------

/// Zustand der Überwachung während eines Laufs.
#[derive(Debug, Clone, Default)]
pub struct Guard {
    pub read_fails: u32,
    /// Zeitpunkt (ms), seit dem die Grenze ununterbrochen erreicht ist
    pub limit_since: Option<u64>,
}

/// Nach jeder Messung: muss der Lauf sofort enden? `since_poll` = Zeit seit dem letzten
/// `cooling_poll`, `gap` = Abstand zur letzten Messung, `slept` = Ruhezustand erkannt.
pub fn check_stop(g: &mut Guard, s: &Sample, limit: f32, since_poll: Duration, gap: Duration, slept: bool) -> Option<End> {
    if slept || gap > Duration::from_secs(MAX_TICK_GAP_SECS) {
        return Some(End::Sleep);
    }
    if since_poll > Duration::from_secs(WATCHDOG_SECS) {
        return Some(End::Watchdog);
    }
    match s.temp {
        None => {
            g.read_fails += 1;
            g.limit_since = None;
            if g.read_fails >= MAX_READ_FAILS {
                return Some(End::ReadFailed);
            }
        }
        Some(t) => {
            g.read_fails = 0;
            if t >= limit {
                let since = *g.limit_since.get_or_insert(s.t);
                if s.t.saturating_sub(since) >= LIMIT_HOLD_SECS * 1000 {
                    return Some(End::Limit);
                }
            } else {
                g.limit_since = None;
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Last-Threads
// ---------------------------------------------------------------------------

/// Rechenarbeit bis `end` oder bis `stop` gesetzt ist. Prüft beides etwa jede Millisekunde.
pub fn burn(end: Instant, stop: &AtomicBool) -> u64 {
    let mut x = 1.000_1f64;
    let mut acc = 0.0f64;
    let mut rounds = 0u64;
    while Instant::now() < end && !stop.load(Ordering::Relaxed) {
        for _ in 0..20_000 {
            x = x * 1.000_000_1 + 0.000_000_1;
            acc += x.sqrt();
        }
        std::hint::black_box(acc);
        rounds += 1;
    }
    rounds
}

fn spawn_load(end: Instant, stop: Arc<AtomicBool>) -> Vec<std::thread::JoinHandle<()>> {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(256);
    (0..n)
        .filter_map(|i| {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name(format!("cooling-load-{i}"))
                .spawn(move || {
                    sys::lower_priority();
                    burn(end, &stop);
                })
                .ok()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Lauf (ein Steuer-Thread) und Befehle
// ---------------------------------------------------------------------------

struct Run {
    stop: Arc<AtomicBool>,
    last_poll: Mutex<Instant>,
    /// Abbruchgrund vom Frontend (gesetzt vor `stop`)
    requested: Mutex<Option<End>>,
    state: Mutex<RunState>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunState {
    pub running: bool,
    pub phase: Option<Phase>,
    pub minutes: u32,
    /// ms seit Start
    pub elapsed: u64,
    /// ms gesamt (Ruhe + Last + Abkühlen)
    pub total: u64,
    pub limit: f32,
    pub vendor: String,
    pub on_battery: bool,
    pub samples: Vec<Sample>,
    pub result: Option<CoolingResult>,
}

static CURRENT: Mutex<Option<Arc<Run>>> = Mutex::new(None);

fn current() -> Option<Arc<Run>> {
    CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Ob der Kühlungs-Check möglich ist – und wenn nicht, warum.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Availability {
    pub available: bool,
    /// "ok" | "admin" | "pawnio" | "unsupported"
    pub reason: String,
    pub text: String,
    pub on_battery: bool,
    pub running: bool,
}

fn on_battery() -> bool {
    crate::battery::imp::present() && crate::battery::imp::read().ac_online == Some(false)
}

#[tauri::command]
pub async fn cooling_status() -> Result<Availability, String> {
    crate::blocking(|| {
        let running = current().is_some_and(|r| r.state.lock().map(|s| s.running).unwrap_or(false));
        let name = crate::pdh::imp::cpu_name().value().cloned().unwrap_or_default();
        let reader = crate::cpu_temp::Reader::open(&name);
        let t = reader.read();
        let (available, reason, text) = match &t.temp {
            crate::val::Val::Ok { .. } => (true, "ok", String::new()),
            crate::val::Val::Admin => (false, "admin", "Für die CPU-Temperatur fehlen Adminrechte.".to_string()),
            crate::val::Val::Na { why } if t.needs_driver => (false, "pawnio", why.clone()),
            crate::val::Val::Na { why } => (false, "unsupported", why.clone()),
            _ => (false, "unsupported", "Die CPU-Temperatur ist nicht lesbar.".to_string()),
        };
        drop(reader);
        Ok(Availability { available, reason: reason.into(), text, on_battery: on_battery(), running })
    })
    .await
}

#[tauri::command]
pub fn cooling_start(minutes: u32) -> Result<(), String> {
    if !DURATIONS_MIN.contains(&minutes) {
        return Err("Ungültige Dauer (erlaubt: 1, 3 oder 5 Minuten).".into());
    }
    let mut slot = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref().is_some_and(|r| r.state.lock().map(|s| s.running).unwrap_or(false)) {
        return Err("Der Kühlungs-Check läuft schon.".into());
    }
    let total = (BASELINE_SECS + u64::from(minutes) * 60 + COOLDOWN_SECS) * 1000;
    let run = Arc::new(Run {
        stop: Arc::new(AtomicBool::new(false)),
        last_poll: Mutex::new(Instant::now()),
        requested: Mutex::new(None),
        state: Mutex::new(RunState {
            running: true,
            phase: Some(Phase::Baseline),
            minutes,
            elapsed: 0,
            total,
            limit: 0.0,
            vendor: String::new(),
            on_battery: false,
            samples: Vec::new(),
            result: None,
        }),
    });
    *slot = Some(run.clone());
    drop(slot);
    std::thread::Builder::new()
        .name("cooling-control".into())
        .spawn(move || control(run, minutes))
        .map_err(|_| "Der Kühlungs-Check konnte nicht gestartet werden.".to_string())?;
    Ok(())
}

/// Zustand abfragen (ab Messung `since`) – hält gleichzeitig den Watchdog wach.
#[tauri::command]
pub fn cooling_poll(since: usize) -> Option<RunState> {
    let run = current()?;
    *run.last_poll.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    let s = run.state.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = s.clone();
    out.samples = s.samples.iter().skip(since).copied().collect();
    Some(out)
}

/// Abbrechen. `reason`: "user" | "hidden" | "closing".
#[tauri::command]
pub fn cooling_stop(reason: String) {
    let end = match reason.as_str() {
        "hidden" => End::Hidden,
        "closing" => End::Closing,
        _ => End::User,
    };
    stop_with(end);
}

/// Sofort stoppen (auch von `RunEvent::Exit`).
pub fn stop_with(end: End) {
    if let Some(run) = current() {
        let mut r = run.requested.lock().unwrap_or_else(|e| e.into_inner());
        r.get_or_insert(end);
        run.stop.store(true, Ordering::SeqCst);
    }
}

fn control(run: Arc<Run>, minutes: u32) {
    let name = crate::pdh::imp::cpu_name().value().cloned().unwrap_or_default();
    let reader = crate::cpu_temp::Reader::open(&name);
    let (vendor, tjmax) = reader.info().unwrap_or(("other", None));
    let limit = limit_for(vendor, tjmax);
    let battery = on_battery();
    let clocks = crate::pdh::imp::CpuCounters::open().ok();
    {
        let mut s = run.state.lock().unwrap_or_else(|e| e.into_inner());
        s.limit = limit;
        s.vendor = vendor.into();
        s.on_battery = battery;
    }
    let start = Instant::now();
    let load_start = start + Duration::from_secs(BASELINE_SECS);
    let load_end = load_start + Duration::from_secs(u64::from(minutes) * 60);
    let finish = load_end + Duration::from_secs(COOLDOWN_SECS);
    let mut threads = Vec::new();
    let mut guard = Guard::default();
    let mut last_tick = Instant::now();
    let mut sleep_ref = sys::sleep_offset();
    let end = loop {
        // eine Sekunde warten – in kleinen Schritten, damit ein Stopp sofort greift
        let next = last_tick + Duration::from_millis(SAMPLE_MS);
        while Instant::now() < next && !run.stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
        if run.stop.load(Ordering::SeqCst) {
            break run.requested.lock().ok().and_then(|r| *r).unwrap_or(End::User);
        }
        let now = Instant::now();
        let gap = now - last_tick;
        last_tick = now;
        let phase = if now < load_start {
            Phase::Baseline
        } else if now < load_end {
            Phase::Load
        } else {
            Phase::Cooldown
        };
        if phase == Phase::Load && threads.is_empty() {
            threads = spawn_load(load_end, run.stop.clone());
        }
        let sample = reader.sample().ok();
        let s = Sample {
            t: (now - start).as_millis() as u64,
            phase,
            temp: sample.map(|x| x.temp),
            clock: clocks.as_ref().and_then(|c| c.clock_mhz().value().copied()),
            throttling: sample.and_then(|x| x.throttling),
        };
        let offset = sys::sleep_offset();
        let slept = matches!((sleep_ref, offset), (Some(a), Some(b)) if b.saturating_sub(a) > 2_000);
        sleep_ref = offset;
        let since_poll = now.saturating_duration_since(*run.last_poll.lock().unwrap_or_else(|e| e.into_inner()));
        let stop = check_stop(&mut guard, &s, limit, since_poll, gap, slept);
        {
            let mut st = run.state.lock().unwrap_or_else(|e| e.into_inner());
            st.samples.push(s);
            st.phase = Some(phase);
            st.elapsed = s.t;
        }
        if let Some(e) = stop {
            break e;
        }
        if now >= finish {
            break End::Done;
        }
    };
    // Last sofort beenden und auf die Threads warten (enden spätestens nach ~1 ms)
    run.stop.store(true, Ordering::SeqCst);
    for t in threads {
        let _ = t.join();
    }
    drop(reader);
    let samples = run.state.lock().map(|s| s.samples.clone()).unwrap_or_default();
    let result = evaluate(&samples, vendor, limit, end, minutes, battery, super::fmt::now_unix());
    if matches!(end, End::Done | End::Limit) && result.status != Status::Unknown {
        let _ = super::store::save_cooling(result.clone());
    }
    let mut st = run.state.lock().unwrap_or_else(|e| e.into_inner());
    st.running = false;
    st.phase = None;
    st.result = Some(result);
}

#[cfg(windows)]
mod sys {
    pub fn lower_priority() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
        // SAFETY: Pseudo-Handle des eigenen Threads.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
    }

    /// Zeit im Energiesparen/Ruhezustand seit dem Start (100 ns): InterruptTime zählt sie mit,
    /// UnbiasedInterruptTime nicht. Wächst die Differenz, hat der PC geschlafen.
    pub fn sleep_offset() -> Option<u64> {
        use windows_sys::Win32::System::WindowsProgramming::{QueryInterruptTime, QueryUnbiasedInterruptTime};
        let (mut biased, mut unbiased) = (0u64, 0u64);
        // SAFETY: Ausgaben werden beschrieben.
        unsafe { QueryInterruptTime(&mut biased) };
        // SAFETY: wie oben.
        if unsafe { QueryUnbiasedInterruptTime(&mut unbiased) } == 0 {
            return None;
        }
        // in ms
        Some(biased.saturating_sub(unbiased) / 10_000)
    }
}

#[cfg(not(windows))]
mod sys {
    pub fn lower_priority() {}
    pub fn sleep_offset() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(vendor: &str, base: f32, load: &[(f32, bool)], cool: f32) -> Vec<Sample> {
        let mut out = Vec::new();
        let mut t = 0;
        let mut push = |phase, temp: f32, thr: Option<bool>, clock: f32| {
            out.push(Sample { t, phase, temp: Some(temp), clock: Some(clock), throttling: thr });
            t += 1000;
        };
        for _ in 0..10 {
            push(Phase::Baseline, base, None, 1200.0);
        }
        for (i, (temp, thr)) in load.iter().enumerate() {
            push(Phase::Load, *temp, (vendor == "intel").then_some(*thr), if i < 5 { 3800.0 } else { 3000.0 });
        }
        for _ in 0..30 {
            push(Phase::Cooldown, cool, None, 1200.0);
        }
        out
    }

    #[test]
    fn grenzen() {
        assert_eq!(limit_for("intel", Some(100.0)), 98.0);
        assert_eq!(limit_for("intel", Some(105.0)), 103.0);
        assert_eq!(limit_for("intel", None), 98.0, "TjMax unbekannt → 100 − 2");
        assert_eq!(limit_for("amd", None), 98.0);
    }

    #[test]
    fn bewertung_intel() {
        let cool = vec![(70.0, false); 60];
        let r = evaluate(&run("intel", 40.0, &cool, 45.0), "intel", 98.0, End::Done, 1, false, 1);
        assert_eq!(r.status, Status::Good);
        assert_eq!(r.baseline, Some(40.0));
        assert_eq!(r.max, Some(70.0));
        assert_eq!(r.clock_start, Some(3800.0));
        assert_eq!(r.clock_end, Some(3000.0));
        assert_eq!(r.after_cooldown, Some(45.0));
        assert!(r.explain.contains("kein Beweis"));
        // 89.4 °C → gerundet 89 → gut; 89.5 → 90 → warm
        assert_eq!(evaluate(&run("intel", 40.0, &[(89.4, false); 60], 45.0), "intel", 98.0, End::Done, 1, false, 1).status, Status::Good);
        assert_eq!(evaluate(&run("intel", 40.0, &[(89.5, false); 60], 45.0), "intel", 98.0, End::Done, 1, false, 1).status, Status::Hint);
        // Drosselung: 3 von 60 (5 %) → nicht mehr gut; 2 von 60 → gut
        let mut l: Vec<(f32, bool)> = vec![(80.0, false); 60];
        l[0].1 = true;
        l[1].1 = true;
        assert_eq!(evaluate(&run("intel", 40.0, &l, 45.0), "intel", 98.0, End::Done, 1, false, 1).status, Status::Good);
        l[2].1 = true;
        assert_eq!(evaluate(&run("intel", 40.0, &l, 45.0), "intel", 98.0, End::Done, 1, false, 1).status, Status::Hint);
        // über 50 % → Problem; genau 50 % → Hinweis
        let half: Vec<(f32, bool)> = (0..60).map(|i| (85.0, i % 2 == 0)).collect();
        assert_eq!(evaluate(&run("intel", 40.0, &half, 45.0), "intel", 98.0, End::Done, 1, false, 1).status, Status::Hint);
        let most: Vec<(f32, bool)> = (0..60).map(|i| (85.0, i < 31)).collect();
        let p = evaluate(&run("intel", 40.0, &most, 45.0), "intel", 98.0, End::Done, 1, false, 1);
        assert_eq!(p.status, Status::Problem);
        assert!(!p.steps.is_empty());
    }

    #[test]
    fn bewertung_amd_und_abbrueche() {
        assert_eq!(evaluate(&run("amd", 40.0, &[(89.0, false); 60], 45.0), "amd", 98.0, End::Done, 1, false, 1).status, Status::Good);
        assert_eq!(evaluate(&run("amd", 40.0, &[(92.0, false); 60], 45.0), "amd", 98.0, End::Done, 1, false, 1).status, Status::Hint);
        let s = run("amd", 40.0, &[(98.0, false); 12], 45.0);
        assert_eq!(evaluate(&s, "amd", 98.0, End::Limit, 1, false, 1).status, Status::Problem);
        for e in [End::User, End::Hidden, End::Closing, End::Watchdog, End::ReadFailed, End::Sleep] {
            let r = evaluate(&s, "amd", 98.0, e, 1, false, 1);
            assert_eq!(r.status, Status::Unknown, "{e:?} wird nicht bewertet");
            assert!(r.steps.is_empty());
        }
        let b = evaluate(&run("amd", 40.0, &[(60.0, false); 60], 45.0), "amd", 98.0, End::Done, 1, true, 1);
        assert!(b.explain.contains("Akkubetrieb"));
        assert_eq!(evaluate(&[], "amd", 98.0, End::Done, 1, false, 1).status, Status::Unknown);
    }

    fn sample(t: u64, temp: Option<f32>) -> Sample {
        Sample { t, phase: Phase::Load, temp, clock: None, throttling: None }
    }

    #[test]
    fn stopp_regeln() {
        let ok = Duration::from_secs(1);
        let mut g = Guard::default();
        // Lesefehler: 2× noch weiter, 3× hintereinander Stopp; ein guter Wert setzt zurück
        assert_eq!(check_stop(&mut g, &sample(0, None), 98.0, ok, ok, false), None);
        assert_eq!(check_stop(&mut g, &sample(1000, None), 98.0, ok, ok, false), None);
        assert_eq!(check_stop(&mut g, &sample(2000, Some(70.0)), 98.0, ok, ok, false), None);
        assert_eq!(check_stop(&mut g, &sample(3000, None), 98.0, ok, ok, false), None);
        assert_eq!(check_stop(&mut g, &sample(4000, None), 98.0, ok, ok, false), None);
        assert_eq!(check_stop(&mut g, &sample(5000, None), 98.0, ok, ok, false), Some(End::ReadFailed));
        // Grenze: erst nach 10 s am Stück
        let mut g = Guard::default();
        for i in 0..10 {
            assert_eq!(check_stop(&mut g, &sample(i * 1000, Some(98.0)), 98.0, ok, ok, false), None, "{i}");
        }
        assert_eq!(check_stop(&mut g, &sample(10_000, Some(99.0)), 98.0, ok, ok, false), Some(End::Limit));
        // Unterbrechung setzt die 10 s zurück
        let mut g = Guard::default();
        for i in 0..9 {
            check_stop(&mut g, &sample(i * 1000, Some(98.0)), 98.0, ok, ok, false);
        }
        assert_eq!(check_stop(&mut g, &sample(9000, Some(97.0)), 98.0, ok, ok, false), None);
        assert_eq!(check_stop(&mut g, &sample(10_000, Some(98.0)), 98.0, ok, ok, false), None);
        // Watchdog: 5 s ok, darüber Stopp
        let mut g = Guard::default();
        assert_eq!(check_stop(&mut g, &sample(0, Some(50.0)), 98.0, Duration::from_secs(5), ok, false), None);
        assert_eq!(check_stop(&mut g, &sample(0, Some(50.0)), 98.0, Duration::from_millis(5001), ok, false), Some(End::Watchdog));
        // Ruhezustand / lange Lücke
        assert_eq!(check_stop(&mut g, &sample(0, Some(50.0)), 98.0, ok, ok, true), Some(End::Sleep));
        assert_eq!(check_stop(&mut g, &sample(0, Some(50.0)), 98.0, ok, Duration::from_secs(6), false), Some(End::Sleep));
    }

    #[test]
    fn last_endet_zur_endzeit_und_bei_stopp() {
        let stop = AtomicBool::new(false);
        let t0 = Instant::now();
        burn(t0 + Duration::from_millis(50), &stop);
        let took = t0.elapsed();
        assert!(took >= Duration::from_millis(50) && took < Duration::from_millis(500), "{took:?}");
        // Stopp-Flag schon gesetzt → sofort zurück, auch wenn die Endzeit weit weg ist
        stop.store(true, Ordering::SeqCst);
        let t1 = Instant::now();
        assert_eq!(burn(t1 + Duration::from_secs(60), &stop), 0);
        assert!(t1.elapsed() < Duration::from_millis(50));
        // Threads mit eigener Endzeit hören ohne Stopp-Flag von selbst auf
        let flag = Arc::new(AtomicBool::new(false));
        let handles = spawn_load(Instant::now() + Duration::from_millis(30), flag);
        assert!(!handles.is_empty());
        let t2 = Instant::now();
        for h in handles {
            h.join().unwrap();
        }
        assert!(t2.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn dauer_nur_aus_der_liste() {
        assert!(cooling_start(2).is_err());
        assert!(cooling_start(0).is_err());
        assert!(cooling_start(60).is_err());
    }
}
