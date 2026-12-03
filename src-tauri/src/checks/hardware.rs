//! Gruppe „Hardware-Zustand“: Laufwerke (SMART, Temperatur, Platz), Akku, Arbeitsspeicher.
//!
//! Datenquellen sind dieselben wie in Infos/Temps (Etappe 1/2):
//! * Laufwerks-Gesundheit: `smart.rs` (NVMe-Log 02h / ATA-SMART) – die Markierungsregeln dort
//!   sind die **eine Quelle** für Infos und Checks.
//! * Laufwerks-Temperatur: `smart::drive_temperature` (Einzelmessung), Schwellen aus `temps.rs`.
//! * Freier Platz: `storage::imp::volumes()` (nur das Systemlaufwerk; Netzlaufwerke werden dort
//!   ohnehin nie abgefragt).
//! * Akku: `battery.rs`, Regeln wie in Infos (`BATTERY_GOOD`/`BATTERY_WORN` in `infoutil.ts`).
//! * Arbeitsspeicher: `hwinfo::memory()` (SMBIOS + GlobalMemoryStatusEx).

use super::fmt::{self, GIB};
use super::{Finding, Status};
use crate::smart::{self, SmartDetails};
use crate::temps::TempReading;
use crate::val::Val;

const G: &str = "hardware";

// ---------------------------------------------------------------------------
// Schwellen (benannt, an einem Ort)
// ---------------------------------------------------------------------------

/// Freier Platz Systemlaufwerk: Hinweis unter 15 % oder unter 25 GB …
pub const FREE_HINT_PCT: f64 = 15.0;
pub const FREE_HINT_BYTES: u64 = 25 * GIB;
/// … Problem unter 5 % oder unter 10 GB.
pub const FREE_PROBLEM_PCT: f64 = 5.0;
pub const FREE_PROBLEM_BYTES: u64 = 10 * GIB;

/// Akku – gespiegelt aus `src/infoutil.ts` (Etappe 1; ein Test vergleicht beide):
/// ab 80 % gut, 60–80 % Hinweis, darunter Problem.
pub const BATTERY_GOOD: f64 = 80.0;
pub const BATTERY_WORN: f64 = 60.0;

/// Arbeitsspeicher: Hinweis unter 8 GB eingebaut. Toleranz, weil manche Firmware ein paar
/// hundert MB für Grafik/Firmware abzieht (8 GB meldet sich dann als 7.8 GB).
pub const MEMORY_MIN_BYTES: u64 = 8 * GIB;
pub const MEMORY_TOLERANCE_BYTES: u64 = GIB / 2;
/// Auslastung ab 90 % = Hinweis (gleich wie `USAGE_WARN` in `infoutil.ts`).
pub const MEMORY_USAGE_HINT: f64 = 0.9;

// ---------------------------------------------------------------------------
// Bewertungen (rein)
// ---------------------------------------------------------------------------

/// Laufwerks-Gesundheit aus den SMART-Details.
pub fn eval_disk_health(index: u32, label: &str, details: &Val<SmartDetails>) -> Finding {
    let id = format!("disk-health-{index}");
    let title = format!("Laufwerk {label}");
    let d = match details {
        Val::Ok { v } => v,
        Val::Admin => {
            return Finding::needs_admin(id, G, title, "SATA-Laufwerke geben ihre SMART-Werte nur an Administratoren heraus.");
        }
        Val::Na { why } => return Finding::unknown(id, G, title, why.clone()),
        Val::Empty { .. } => return Finding::unknown(id, G, title, "Das Laufwerk meldet keine SMART-Werte."),
    };
    let wear = d.nvme.as_ref().map(|h| format!(" · {} % verbraucht", h.percentage_used)).unwrap_or_default();
    match smart::worst_mark(&d.marks) {
        None => Finding::new(id, G, title, Status::Good, format!("unauffällig{wear}"), "Die SMART-Werte des Laufwerks zeigen keine Auffälligkeiten."),
        Some(level) => {
            let problem = level == "err";
            let explain = d.marks.iter().map(|m| m.text.as_str()).collect::<Vec<_>>().join(" ");
            let f = Finding::new(
                id,
                G,
                title,
                if problem { Status::Problem } else { Status::Hint },
                if problem { "Fehler gemeldet".to_string() } else { format!("Verschleiss erkannt{wear}") },
                explain,
            );
            if problem {
                f.steps(&[
                    "Wichtige Daten sofort sichern – das Laufwerk kann jederzeit ausfallen.",
                    "Laufwerk ersetzen lassen (IT oder Fachhandel).",
                ])
            } else {
                f.steps(&["Wichtige Daten sichern.", "Ersatz des Laufwerks planen."])
            }
        }
    }
}

/// Laufwerks-Temperatur (Einzelmessung) mit den Schwellen aus Etappe 2.
pub fn eval_disk_temp(index: u32, label: &str, reading: &Val<TempReading>) -> Finding {
    let id = format!("disk-temp-{index}");
    let title = format!("Temperatur {label}");
    let r = match reading {
        Val::Ok { v } => v,
        Val::Admin => return Finding::needs_admin(id, G, title, "Die Temperatur dieses SATA-Laufwerks lässt sich nur mit Adminrechten lesen."),
        Val::Na { why } => return Finding::unknown(id, G, title, why.clone()),
        Val::Empty { .. } => return Finding::unknown(id, G, title, "Das Laufwerk meldet keine Temperatur."),
    };
    let value = format!("{} °C", fmt::num(f64::from(r.value).round(), 0));
    let src = if r.limits.source == "device" { "laut Laufwerk" } else { "Standard" };
    let limits = format!("(Grenzen {src}: warm ab {} °C, heiss ab {} °C)", r.limits.warm.round(), r.limits.hot.round());
    match r.level {
        "ok" => Finding::new(id, G, title, Status::Good, value, format!("Die Temperatur ist im normalen Bereich {limits}.")),
        level => {
            let hot = level == "hot";
            Finding::new(
                id,
                G,
                title,
                if hot { Status::Problem } else { Status::Hint },
                value,
                format!("Das Laufwerk ist {} {limits}. Dauerhaft hohe Temperaturen verkürzen die Lebensdauer.", if hot { "heiss" } else { "warm" }),
            )
            .steps(&[
                "Lüftungsschlitze frei halten, Gerät nicht auf weiche Unterlagen stellen.",
                "Lüfter und Staub prüfen (lassen).",
                "Wenn das Laufwerk dauernd heiss ist: Einbauort oder Kühlung verbessern.",
            ])
        }
    }
}

/// Freier Platz auf dem Systemlaufwerk.
pub fn eval_free_space(letter: &str, free: u64, size: u64) -> Finding {
    let id = "free-space";
    let title = format!("Freier Platz {letter}");
    if size == 0 {
        return Finding::unknown(id, G, title, "Windows meldet keine Grösse für das Systemlaufwerk.");
    }
    let pct = free as f64 * 100.0 / size as f64;
    let value = format!("{} frei von {} ({} %)", fmt::bytes(free), fmt::bytes(size), fmt::num(pct.floor(), 0));
    let status = if pct < FREE_PROBLEM_PCT || free < FREE_PROBLEM_BYTES {
        Status::Problem
    } else if pct < FREE_HINT_PCT || free < FREE_HINT_BYTES {
        Status::Hint
    } else {
        Status::Good
    };
    let explain = match status {
        Status::Good => "Auf dem Systemlaufwerk ist genug Platz frei.",
        Status::Hint => "Auf dem Systemlaufwerk wird es eng – Windows-Updates brauchen oft 10–20 GB.",
        _ => "Das Systemlaufwerk ist fast voll – Updates können scheitern und Windows wird langsam.",
    };
    let f = Finding::new(id, G, title, status, value, explain);
    if status == Status::Good {
        return f;
    }
    f.steps(&[
        "Speicheroptimierung öffnen und „Temporäre Dateien“ bereinigen.",
        "Downloads-Ordner und Papierkorb leeren.",
        "Nicht benötigte Programme deinstallieren.",
    ])
    .open("storagesense")
}

/// Akkuzustand (Kapazität im Vergleich zu neu).
pub fn eval_battery(n: usize, total: usize, health: &Val<f64>) -> Finding {
    let id = format!("battery-{n}");
    let title = if total > 1 { format!("Akku {}", n + 1) } else { "Akku".to_string() };
    let pct = match health {
        Val::Ok { v } => *v,
        Val::Na { why } => return Finding::unknown(id, G, title, why.clone()),
        _ => return Finding::unknown(id, G, title, "Der Akku meldet keine Kapazität."),
    };
    let value = format!("{} % der ursprünglichen Kapazität", fmt::num(pct.floor(), 0));
    if pct >= BATTERY_GOOD {
        return Finding::new(id, G, title, Status::Good, value, "Der Akku hat noch den grössten Teil seiner ursprünglichen Kapazität.");
    }
    let worn = pct >= BATTERY_WORN;
    Finding::new(
        id,
        G,
        title,
        if worn { Status::Hint } else { Status::Problem },
        value,
        if worn {
            "Der Akku hat merklich an Kapazität verloren – die Laufzeit ist kürzer als neu."
        } else {
            "Der Akku hat viel Kapazität verloren – ein Austausch lohnt sich."
        },
    )
    .steps(&[
        "Akku-Tausch abklären (IT oder Hersteller; bei Firmengeräten oft über Garantie/Service).",
        "Bis dahin: Gerät möglichst am Netzteil betreiben.",
    ])
}

/// Arbeitsspeicher: eingebaut und aktuelle Auslastung (Momentaufnahme).
pub fn eval_memory(installed: Option<u64>, usable: Option<u64>, used: Option<u64>) -> Finding {
    let id = "memory";
    let title = "Arbeitsspeicher";
    let Some(inst) = installed.or(usable).filter(|&b| b > 0) else {
        return Finding::unknown(id, G, title, "Windows meldet die Grösse des Arbeitsspeichers nicht.");
    };
    let usage = match (used, usable) {
        (Some(u), Some(t)) if t > 0 => Some(u as f64 / t as f64),
        _ => None,
    };
    let small = inst + MEMORY_TOLERANCE_BYTES < MEMORY_MIN_BYTES;
    let busy = usage.is_some_and(|u| u >= MEMORY_USAGE_HINT);
    let usage_txt = usage.map(|u| format!(" · {} % belegt", fmt::num((u * 100.0).floor(), 0))).unwrap_or_default();
    let value = format!("{} eingebaut{usage_txt}", fmt::bytes(inst));
    if !small && !busy {
        return Finding::new(id, G, title, Status::Good, value, "Genug Arbeitsspeicher für Büroarbeit, die Auslastung ist im Rahmen (Momentaufnahme).");
    }
    let mut explain = Vec::new();
    let mut f = Finding::new(id, G, title, Status::Hint, value, "");
    if small {
        explain.push("Unter 8 GB wird Windows mit Browser und Office schnell zäh.");
    }
    if busy {
        explain.push("Der Speicher ist gerade fast voll (Momentaufnahme – kann sich schnell ändern).");
        f = f.step("Im Task-Manager unter „Prozesse“ nach Arbeitsspeicher sortieren und unnötige Programme schliessen.");
    }
    if small {
        f = f.step("Prüfen, ob sich Arbeitsspeicher nachrüsten lässt (Modul Infos → Hardware: Steckplätze; bei „fest verbaut“ geht es nicht).");
    }
    f.explain = explain.join(" ");
    f.open("taskmgr")
}

// ---------------------------------------------------------------------------
// Sammeln (Windows)
// ---------------------------------------------------------------------------

/// Laufwerke, die geprüft werden: keine virtuellen, keine USB-Datenträger (melden fast nie
/// SMART-Werte – das wäre nur graues Rauschen).
fn checked_disks() -> Result<Vec<crate::storage::PhysicalDisk>, String> {
    Ok(crate::storage::physical_disks()?.into_iter().filter(|d| d.kind != "virtual" && d.kind != "usb").collect())
}

fn disk_label(d: &crate::storage::PhysicalDisk) -> String {
    // Modell, nie die Seriennummer (das Ergebnis wird gespeichert)
    d.model.value().cloned().unwrap_or_else(|| format!("Nr. {}", d.index))
}

pub fn disk_health() -> Vec<Finding> {
    match checked_disks() {
        Ok(disks) if disks.is_empty() => vec![Finding::unknown("disk-health", G, "Laufwerks-Gesundheit", "Windows meldet keine internen Laufwerke.")],
        Ok(disks) => disks.iter().map(|d| eval_disk_health(d.index, &disk_label(d), &smart::imp::details(d.index))).collect(),
        Err(e) => vec![Finding::unknown("disk-health", G, "Laufwerks-Gesundheit", e)],
    }
}

pub fn disk_temp() -> Vec<Finding> {
    match checked_disks() {
        Ok(disks) => disks.iter().map(|d| eval_disk_temp(d.index, &disk_label(d), &smart::drive_temperature(d.index, &d.kind))).collect(),
        Err(e) => vec![Finding::unknown("disk-temp", G, "Laufwerks-Temperatur", e)],
    }
}

pub fn free_space() -> Vec<Finding> {
    let title = "Freier Platz Systemlaufwerk";
    let vols = match crate::storage::imp::volumes() {
        Ok(v) => v,
        Err(e) => return vec![Finding::unknown("free-space", G, title, e)],
    };
    let Some(sys) = vols.iter().find(|v| v.system) else {
        return vec![Finding::unknown("free-space", G, title, "Das Systemlaufwerk wurde nicht gefunden.")];
    };
    match (sys.free.value(), sys.size.value()) {
        (Some(&free), Some(&size)) => vec![eval_free_space(&sys.letter, free, size)],
        _ => vec![Finding::unknown("free-space", G, title, "Windows meldet den freien Platz nicht.")],
    }
}

pub fn battery() -> Vec<Finding> {
    if !crate::battery::imp::present() {
        return Vec::new(); // kein Akku (Desktop/Mini-PC) → trifft nicht zu
    }
    let info = crate::battery::imp::read();
    match &info.batteries {
        Val::Ok { v } if !v.is_empty() => {
            v.iter().enumerate().map(|(i, b)| eval_battery(i, v.len(), &b.health.clone().map(|h| h.percent))).collect()
        }
        Val::Na { why } => vec![Finding::unknown("battery-0", G, "Akku", why.clone())],
        _ => vec![Finding::unknown("battery-0", G, "Akku", "Der Akku meldet keine Werte.")],
    }
}

pub fn memory() -> Vec<Finding> {
    let m = crate::hwinfo::memory();
    vec![eval_memory(m.installed.value().copied(), m.usable.value().copied(), m.used.value().copied())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smart::SmartMark;
    use crate::temps::{limits_for, reading, SensorKind};

    fn details(marks: Vec<(&'static str, &str)>) -> Val<SmartDetails> {
        Val::ok(SmartDetails {
            protocol: "ata",
            nvme: None,
            ata: Some(vec![]),
            marks: marks.into_iter().map(|(level, t)| SmartMark { level, text: t.into() }).collect(),
        })
    }

    #[test]
    fn laufwerks_gesundheit() {
        assert_eq!(eval_disk_health(0, "X", &details(vec![])).status, Status::Good);
        let h = eval_disk_health(0, "X", &details(vec![("warn", "5 Sektoren …")]));
        assert_eq!(h.status, Status::Hint);
        assert!(h.steps.iter().any(|s| s.contains("sichern")));
        let p = eval_disk_health(0, "X", &details(vec![("warn", "a"), ("err", "b")]));
        assert_eq!(p.status, Status::Problem);
        let a = eval_disk_health(1, "X", &Val::Admin);
        assert_eq!((a.status, a.admin), (Status::Unknown, true));
        let n = eval_disk_health(1, "X", &Val::na("RST"));
        assert_eq!((n.status, n.explain.as_str()), (Status::Unknown, "RST"));
        assert_eq!(n.id, "disk-health-1");
    }

    #[test]
    fn laufwerks_temperatur_grenzen() {
        let r = |v: f32| Val::ok(reading(v, limits_for(SensorKind::Ssd, None, None)).unwrap());
        assert_eq!(eval_disk_temp(0, "X", &r(64.4)).status, Status::Good);
        assert_eq!(eval_disk_temp(0, "X", &r(65.0)).status, Status::Hint);
        assert_eq!(eval_disk_temp(0, "X", &r(74.0)).status, Status::Hint);
        assert_eq!(eval_disk_temp(0, "X", &r(75.0)).status, Status::Problem);
        let hdd = Val::ok(reading(45.0, limits_for(SensorKind::Hdd, None, None)).unwrap());
        assert_eq!(eval_disk_temp(0, "X", &hdd).status, Status::Hint);
        assert_eq!(eval_disk_temp(0, "X", &Val::Admin).admin, true);
    }

    #[test]
    fn freier_platz_grenzen() {
        let size = 500 * GIB;
        // 15 % von 500 GB = 75 GB
        assert_eq!(eval_free_space("C:", 75 * GIB, size).status, Status::Good);
        assert_eq!(eval_free_space("C:", 75 * GIB - 1, size).status, Status::Hint);
        // 5 % = 25 GB
        assert_eq!(eval_free_space("C:", 25 * GIB, size).status, Status::Hint);
        assert_eq!(eval_free_space("C:", 25 * GIB - 1, size).status, Status::Problem);
        // kleine eMMC 64 GB: 20 GB frei = 31 %, aber unter 25 GB → Hinweis
        assert_eq!(eval_free_space("C:", 20 * GIB, 64 * GIB).status, Status::Hint);
        // 25 GB genau → nicht mehr unter 25 GB
        assert_eq!(eval_free_space("C:", 25 * GIB, 100 * GIB).status, Status::Good);
        // unter 10 GB immer Problem, auch wenn prozentual viel
        assert_eq!(eval_free_space("C:", 10 * GIB - 1, 32 * GIB).status, Status::Problem);
        assert_eq!(eval_free_space("C:", 10 * GIB, 32 * GIB).status, Status::Hint);
        assert_eq!(eval_free_space("C:", 1, 0).status, Status::Unknown);
        let f = eval_free_space("C:", GIB, size);
        assert_eq!(f.open.as_deref(), Some("storagesense"));
        assert!(f.value.contains("C:") || f.title.contains("C:"));
    }

    #[test]
    fn akku_grenzen() {
        assert_eq!(eval_battery(0, 1, &Val::ok(80.0)).status, Status::Good);
        assert_eq!(eval_battery(0, 1, &Val::ok(79.9)).status, Status::Hint);
        assert_eq!(eval_battery(0, 1, &Val::ok(60.0)).status, Status::Hint);
        assert_eq!(eval_battery(0, 1, &Val::ok(59.9)).status, Status::Problem);
        assert_eq!(eval_battery(0, 1, &Val::na("x")).status, Status::Unknown);
        assert_eq!(eval_battery(1, 2, &Val::ok(90.0)).title, "Akku 2");
    }

    #[test]
    fn arbeitsspeicher_grenzen() {
        assert_eq!(eval_memory(Some(8 * GIB), Some(8 * GIB), Some(4 * GIB)).status, Status::Good);
        // 7.8 GB gemeldet (Firmware zieht etwas ab) → noch „8 GB“
        assert_eq!(eval_memory(Some(8 * GIB - GIB / 5), None, None).status, Status::Good);
        assert_eq!(eval_memory(Some(4 * GIB), Some(4 * GIB), Some(GIB)).status, Status::Hint);
        // Auslastung 90 % genau → Hinweis, 89 % nicht
        assert_eq!(eval_memory(Some(16 * GIB), Some(100), Some(90)).status, Status::Hint);
        assert_eq!(eval_memory(Some(16 * GIB), Some(100), Some(89)).status, Status::Good);
        assert_eq!(eval_memory(None, None, None).status, Status::Unknown);
        let f = eval_memory(Some(4 * GIB), Some(100), Some(95));
        assert_eq!(f.steps.len(), 2);
        assert!(f.explain.contains("Momentaufnahme"));
    }
}
