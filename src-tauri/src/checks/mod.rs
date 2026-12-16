//! Modul „Checks“ (Etappe 3): Prüfungen mit Ampel und „Was tun“ – **ausschliesslich lesend**.
//!
//! Aufbau:
//! * Jede Prüfung ist ein `Job` (feste Liste `JOBS`). Das Frontend startet sie einzeln mit
//!   `checks_run(id)` – nur auf Klick, nie automatisch, nie im Hintergrund.
//! * Jeder Job läuft auf einem eigenen Worker-Thread mit Zeitlimit. Hängt er oder geht etwas
//!   schief, wird nur DIESE Zeile „nicht prüfbar“ (mit Grund) – der Rest läuft weiter.
//! * Datensammeln und Bewerten sind getrennt: Die Sammel-Funktionen lesen Windows aus
//!   (`#[cfg(windows)]`), die Bewertungen sind reine Funktionen `Messwerte → Befund` mit Tests.
//! * Keine Netzwerkzugriffe, keine Änderungen am System. Höchstens auf Klick die passende
//!   Windows-Stelle öffnen – nur über die feste Liste in `open.rs` (das Frontend schickt eine ID).
//! * Das letzte Ergebnis wird in config.json gespeichert, gebunden an das Gerät (Hash der
//!   MachineGuid, siehe `store.rs`) – auf einem USB-Stick erscheint nie das Ergebnis eines anderen PCs.
//!
//! Schwellen stehen als benannte Konstanten bei der jeweiligen Prüfung; vorhandene Regeln
//! (Temperaturen `temps.rs`, SMART `smart.rs`, Akku `battery.rs`) werden wiederverwendet.

pub mod cooling;
pub mod fmt;
pub mod hardware;
pub mod open;
pub mod repair;
pub mod security;
pub mod store;
pub mod win11;
pub mod windows;

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Ergebnis einer Prüfung. „Nicht prüfbar“ zählt nie als „gut“.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// in Ordnung (grün)
    Good,
    /// Hinweis (gelb)
    Hint,
    /// Problem (rot)
    Problem,
    /// nicht prüfbar (grau, immer mit Grund)
    Unknown,
}

/// Gruppen (Karten) – Reihenfolge wie im Modul.
pub const GROUPS: &[&str] = &["hardware", "windows", "security", "win11"];

/// Ein Befund = eine Zeile im Modul.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// eindeutig, z. B. "disk-health-0"
    pub id: String,
    /// "hardware" | "windows" | "security" | "win11"
    pub group: String,
    /// Name der Prüfung, z. B. „Freier Platz C:“
    pub title: String,
    pub status: Status,
    /// gemessener Wert, kurz („23 GB frei (5 %)“)
    pub value: String,
    /// ein Satz Erklärung (bei „nicht prüfbar“: der Grund)
    pub explain: String,
    /// „Was tun“ in kurzen Schritten (nur bei Hinweis/Problem)
    #[serde(default)]
    pub steps: Vec<String>,
    /// Öffnen-Ziel aus der festen Liste (`open.rs`), z. B. "storagesense"
    #[serde(default)]
    pub open: Option<String>,
    /// nicht prüfbar, weil Adminrechte fehlen (Oberfläche bietet den Neustart an)
    #[serde(default)]
    pub admin: bool,
    /// zusätzliche Zeilen (z. B. Geräteliste), höchstens einige Dutzend
    #[serde(default)]
    pub details: Vec<String>,
}

impl Finding {
    pub fn new(id: impl Into<String>, group: &str, title: impl Into<String>, status: Status, value: impl Into<String>, explain: impl Into<String>) -> Finding {
        Finding {
            id: id.into(),
            group: group.into(),
            title: title.into(),
            status,
            value: value.into(),
            explain: explain.into(),
            steps: Vec::new(),
            open: None,
            admin: false,
            details: Vec::new(),
        }
    }

    /// „Nicht prüfbar“ mit Grund.
    pub fn unknown(id: impl Into<String>, group: &str, title: impl Into<String>, why: impl Into<String>) -> Finding {
        Finding::new(id, group, title, Status::Unknown, "nicht prüfbar", why)
    }

    /// „Nicht prüfbar“, weil Adminrechte fehlen.
    pub fn needs_admin(id: impl Into<String>, group: &str, title: impl Into<String>, why: impl Into<String>) -> Finding {
        let mut f = Finding::new(id, group, title, Status::Unknown, "nur mit Adminrechten", why);
        f.admin = true;
        f
    }

    pub fn steps(mut self, steps: &[&str]) -> Finding {
        self.steps = steps.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn step(mut self, s: impl Into<String>) -> Finding {
        self.steps.push(s.into());
        self
    }

    pub fn open(mut self, target: &str) -> Finding {
        debug_assert!(open::is_known(target), "unbekanntes Öffnen-Ziel {target}");
        self.open = Some(target.into());
        self
    }

    pub fn details(mut self, lines: Vec<String>) -> Finding {
        self.details = lines;
        self
    }
}

/// Satz für Sicherheitsthemen in „Was tun“.
pub const IT_HINT: &str = "Auf Firmengeräten zuerst mit der IT abklären.";

// ---------------------------------------------------------------------------
// Jobs (feste Liste)
// ---------------------------------------------------------------------------

pub struct Job {
    pub id: &'static str,
    pub group: &'static str,
    /// Name für „nicht prüfbar“ bei Zeitüberschreitung
    pub title: &'static str,
    pub timeout: Duration,
    pub run: fn() -> Vec<Finding>,
}

const fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

/// Alle Prüfungen in Anzeige-Reihenfolge. Eine Prüfung kann mehrere Befunde liefern (je
/// Laufwerk) oder keinen (trifft nicht zu, z. B. Akku auf einem Desktop).
pub const JOBS: &[Job] = &[
    Job { id: "disk-health", group: "hardware", title: "Laufwerks-Gesundheit", timeout: secs(25), run: hardware::disk_health },
    Job { id: "disk-temp", group: "hardware", title: "Laufwerks-Temperatur", timeout: secs(15), run: hardware::disk_temp },
    Job { id: "free-space", group: "hardware", title: "Freier Platz Systemlaufwerk", timeout: secs(10), run: hardware::free_space },
    Job { id: "battery", group: "hardware", title: "Akku", timeout: secs(10), run: hardware::battery },
    Job { id: "memory", group: "hardware", title: "Arbeitsspeicher", timeout: secs(10), run: hardware::memory },
    Job { id: "win-support", group: "windows", title: "Windows-Version unterstützt", timeout: secs(10), run: windows::support },
    Job { id: "win-update", group: "windows", title: "Letztes Windows-Update", timeout: secs(20), run: windows::last_update },
    Job { id: "reboot", group: "windows", title: "Neustart ausstehend", timeout: secs(5), run: windows::reboot_pending },
    Job { id: "uptime", group: "windows", title: "Laufzeit seit dem letzten Start", timeout: secs(5), run: windows::uptime },
    Job { id: "activation", group: "windows", title: "Aktivierung", timeout: secs(10), run: windows::activation },
    Job { id: "devices", group: "windows", title: "Geräte-Manager", timeout: secs(15), run: windows::devices },
    Job { id: "gpu-driver", group: "windows", title: "Grafiktreiber", timeout: secs(10), run: windows::gpu_driver },
    Job { id: "crashes", group: "windows", title: "Abstürze (30 Tage)", timeout: secs(15), run: windows::crashes },
    Job { id: "antivirus", group: "security", title: "Virenschutz", timeout: secs(10), run: security::antivirus },
    Job { id: "firewall", group: "security", title: "Firewall", timeout: secs(10), run: security::firewall },
    Job { id: "bitlocker", group: "security", title: "Verschlüsselung Systemlaufwerk", timeout: secs(20), run: security::bitlocker },
    Job { id: "secure-boot", group: "security", title: "Secure Boot", timeout: secs(5), run: security::secure_boot },
    Job { id: "tpm", group: "security", title: "TPM", timeout: secs(10), run: security::tpm },
    Job { id: "win11", group: "win11", title: "Windows-11-Bereitschaft", timeout: secs(20), run: win11::readiness },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobInfo {
    pub id: &'static str,
    pub group: &'static str,
    pub title: &'static str,
}

pub fn job_by_id(id: &str) -> Option<&'static Job> {
    JOBS.iter().find(|j| j.id == id)
}

/// Einen Job mit Zeitlimit ausführen. Hängt er, wird er „nicht prüfbar“ (der Thread läuft im
/// Hintergrund zu Ende und wird verworfen – alle Sammel-Funktionen haben eigene Zeitlimits
/// bzw. sind kurz). Eine Panik im Job wird ebenfalls zu „nicht prüfbar“.
pub fn run_with_timeout(job: &'static Job) -> Vec<Finding> {
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new().name(format!("check-{}", job.id)).spawn(move || {
        let _ = tx.send((job.run)());
    });
    if spawned.is_err() {
        return vec![Finding::unknown(job.id, job.group, job.title, "Die Prüfung konnte nicht gestartet werden.")];
    }
    match rx.recv_timeout(job.timeout) {
        Ok(list) => list,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            vec![Finding::unknown(job.id, job.group, job.title, format!("Zeitlimit von {} s überschritten – Windows hat nicht rechtzeitig geantwortet.", job.timeout.as_secs()))]
        }
        // Sender weg ohne Ergebnis = Panik im Job
        Err(_) => vec![Finding::unknown(job.id, job.group, job.title, "Bei der Prüfung ist ein interner Fehler aufgetreten.")],
    }
}

/// Liste der Prüfungen (für Fortschritt und Reihenfolge im Frontend).
#[tauri::command]
pub fn checks_jobs() -> Vec<JobInfo> {
    JOBS.iter().map(|j| JobInfo { id: j.id, group: j.group, title: j.title }).collect()
}

/// Eine Prüfung ausführen (nur IDs aus `JOBS`).
#[tauri::command]
pub async fn checks_run(id: String) -> Result<Vec<Finding>, String> {
    let job = job_by_id(&id).ok_or("Unbekannte Prüfung.")?;
    crate::blocking(move || Ok(run_with_timeout(job))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_eindeutig_und_gruppen_bekannt() {
        for (i, j) in JOBS.iter().enumerate() {
            assert!(GROUPS.contains(&j.group), "{}", j.id);
            assert!(JOBS[..i].iter().all(|k| k.id != j.id), "doppelt: {}", j.id);
            assert!(j.timeout.as_secs() >= 5 && j.timeout.as_secs() <= 30, "{}", j.id);
        }
        // Zeitbudget: auch nacheinander (3 parallel im Frontend) bleibt der Lauf im Rahmen
        let total: u64 = JOBS.iter().map(|j| j.timeout.as_secs()).sum();
        assert!(total / 3 <= 90, "Zeitlimits zu grosszügig: {total} s");
    }

    #[test]
    fn unbekannte_prufung() {
        assert!(job_by_id("rm -rf").is_none());
        assert!(job_by_id("disk-health").is_some());
    }

    fn slow() -> Vec<Finding> {
        std::thread::sleep(Duration::from_secs(3));
        vec![]
    }
    fn boom() -> Vec<Finding> {
        panic!("absichtlich")
    }
    static SLOW: Job = Job { id: "slow", group: "hardware", title: "Langsam", timeout: Duration::from_millis(200), run: slow };
    static BOOM: Job = Job { id: "boom", group: "hardware", title: "Kaputt", timeout: Duration::from_secs(5), run: boom };

    #[test]
    fn zeitlimit_und_panik_werden_nicht_pruefbar() {
        let t = run_with_timeout(&SLOW);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].status, Status::Unknown);
        assert!(t[0].explain.contains("Zeitlimit"));
        let b = run_with_timeout(&BOOM);
        assert_eq!(b[0].status, Status::Unknown);
        assert!(b[0].explain.contains("interner Fehler"));
    }

    #[test]
    fn json_form() {
        let f = Finding::new("x", "hardware", "T", Status::Hint, "v", "e").steps(&["a"]).open("taskmgr");
        let j = serde_json::to_value(&f).unwrap();
        assert_eq!(j["status"], "hint");
        assert_eq!(j["open"], "taskmgr");
        assert_eq!(j["steps"][0], "a");
        let u = serde_json::to_value(Finding::needs_admin("y", "security", "B", "w")).unwrap();
        assert_eq!(u["status"], "unknown");
        assert_eq!(u["admin"], true);
    }
}
