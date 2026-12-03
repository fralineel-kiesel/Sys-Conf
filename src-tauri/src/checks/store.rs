//! Letztes Ergebnis der Checks (und des Kühlungs-Checks) – **gebunden an das Gerät**.
//!
//! Gespeichert in config.json (über `config.rs`, Feld `checksLast`, setzt nur das Backend).
//! Schlüssel ist ein Hash der MachineGuid (`HKLM\SOFTWARE\Microsoft\Cryptography`), nie die
//! Guid selbst und nie eine Seriennummer. Im portablen Modus (USB-Stick) liegen so bis zu
//! `MAX_MACHINES` Geräte nebeneinander – angezeigt wird immer nur das Ergebnis DIESES PCs.
//!
//! Das Frontend schickt das Ergebnis eines Laufs; hier wird alles streng geprüft (Längen,
//! Gruppen, Öffnen-Ziele) – Ungültiges wird verworfen, nicht repariert.

use super::cooling::CoolingResult;
use super::{open, Finding, GROUPS};
use serde::{Deserialize, Serialize};

/// Höchstens so viele Geräte in einer config.json (älteste fliegen raus).
pub const MAX_MACHINES: usize = 8;
const MAX_FINDINGS: usize = 120;
const MAX_TEXT: usize = 600;
const MAX_STEPS: usize = 8;
const MAX_DETAILS: usize = 60;

/// Ein Lauf von „Prüfung starten“.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckRun {
    /// Unix-Sekunden (Ende des Laufs)
    pub at: i64,
    /// Dauer in Sekunden
    #[serde(default)]
    pub duration_sec: u32,
    pub admin: bool,
    pub findings: Vec<Finding>,
}

/// Eintrag pro Gerät.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineRecord {
    /// Hash der MachineGuid (hex, 32 Zeichen)
    pub machine: String,
    #[serde(default)]
    pub checks: Option<CheckRun>,
    #[serde(default)]
    pub cooling: Option<CoolingResult>,
}

/// Was das Frontend bekommt (ohne Geräte-Hash).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastResult {
    pub checks: Option<CheckRun>,
    pub cooling: Option<CoolingResult>,
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Geräte-Schlüssel aus der MachineGuid: SHA-256 mit festem Präfix, gekürzt.
pub fn machine_key(guid: &str) -> Option<String> {
    let g = guid.trim();
    if g.len() < 8 || g.len() > 64 {
        return None;
    }
    let digest = crate::sha256::digest(format!("sys-conf-checks:{}", g.to_ascii_lowercase()).as_bytes());
    Some(crate::sha256::hex(&digest)[..32].to_string())
}

pub fn is_machine_key(k: &str) -> bool {
    k.len() == 32 && k.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn clean_text(s: &str, max: usize) -> Result<String, String> {
    if s.chars().count() > max {
        return Err("Text zu lang.".into());
    }
    // Zeilenumbrüche sind in Texten nicht vorgesehen – Steuerzeichen werden abgelehnt
    if s.chars().any(char::is_control) {
        return Err("Ungültige Zeichen.".into());
    }
    Ok(s.to_string())
}

pub fn check_finding(f: &Finding) -> Result<Finding, String> {
    let id_ok = !f.id.is_empty() && f.id.len() <= 48 && f.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !id_ok {
        return Err("Ungültige ID.".into());
    }
    if !GROUPS.contains(&f.group.as_str()) {
        return Err("Unbekannte Gruppe.".into());
    }
    if let Some(o) = &f.open {
        if !open::is_known(o) {
            return Err("Unbekanntes Öffnen-Ziel.".into());
        }
    }
    if f.steps.len() > MAX_STEPS || f.details.len() > MAX_DETAILS {
        return Err("Zu viele Einträge.".into());
    }
    Ok(Finding {
        id: f.id.clone(),
        group: f.group.clone(),
        title: clean_text(&f.title, 120)?,
        status: f.status,
        value: clean_text(&f.value, 200)?,
        explain: clean_text(&f.explain, MAX_TEXT)?,
        steps: f.steps.iter().map(|s| clean_text(s, MAX_TEXT)).collect::<Result<_, _>>()?,
        open: f.open.clone(),
        admin: f.admin,
        details: f.details.iter().map(|s| clean_text(s, 200)).collect::<Result<_, _>>()?,
    })
}

pub fn check_run(r: &CheckRun) -> Result<CheckRun, String> {
    if r.findings.len() > MAX_FINDINGS {
        return Err("Zu viele Befunde.".into());
    }
    // Zeitpunkt plausibel: nach 2024 und nicht weit in der Zukunft
    if r.at < 1_700_000_000 || r.at > super::fmt::now_unix() + 86_400 {
        return Err("Ungültiger Zeitpunkt.".into());
    }
    Ok(CheckRun {
        at: r.at,
        duration_sec: r.duration_sec.min(3600),
        admin: r.admin,
        findings: r.findings.iter().map(check_finding).collect::<Result<_, _>>()?,
    })
}

/// Eintrag für dieses Gerät einsetzen/ersetzen; dieses Gerät kommt nach vorne, die Liste
/// bleibt höchstens `MAX_MACHINES` lang. Ungültige Einträge (alte Dateien) fliegen raus.
pub fn upsert(list: &[MachineRecord], machine: &str, f: impl FnOnce(&mut MachineRecord)) -> Vec<MachineRecord> {
    let mut rec = list.iter().find(|r| r.machine == machine).cloned().unwrap_or(MachineRecord { machine: machine.into(), checks: None, cooling: None });
    f(&mut rec);
    let mut out = vec![rec];
    out.extend(list.iter().filter(|r| r.machine != machine && is_machine_key(&r.machine)).cloned());
    out.truncate(MAX_MACHINES);
    out
}

/// Nur der Eintrag dieses Geräts – nie der eines anderen PCs.
pub fn find(list: &[MachineRecord], machine: &str) -> LastResult {
    match list.iter().find(|r| r.machine == machine) {
        Some(r) => LastResult { checks: r.checks.clone(), cooling: r.cooling.clone() },
        None => LastResult { checks: None, cooling: None },
    }
}

/// Beim Laden aus config.json: Ungültiges verwerfen.
pub fn sanitize(list: Vec<MachineRecord>) -> Vec<MachineRecord> {
    list.into_iter()
        .filter(|r| is_machine_key(&r.machine))
        .map(|r| MachineRecord { checks: r.checks.as_ref().and_then(|c| check_run(c).ok()), ..r })
        .take(MAX_MACHINES)
        .collect()
}

// ---------------------------------------------------------------------------
// Gerät + Befehle
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub fn this_machine() -> Option<String> {
    use crate::winreg::{read_string, Root};
    let guid = read_string(Root::LocalMachine, r"SOFTWARE\Microsoft\Cryptography", "MachineGuid").ok().flatten()?;
    machine_key(&guid)
}

#[cfg(not(windows))]
pub fn this_machine() -> Option<String> {
    None
}

const NO_MACHINE: &str = "Dieses Gerät lässt sich nicht eindeutig erkennen – das Ergebnis wird nicht gespeichert.";

#[tauri::command]
pub fn checks_load_last() -> LastResult {
    match this_machine() {
        Some(m) => find(&crate::config::load_checks_last(), &m),
        None => LastResult { checks: None, cooling: None },
    }
}

#[tauri::command]
pub fn checks_save_last(run: CheckRun) -> Result<(), String> {
    let run = check_run(&run)?;
    let m = this_machine().ok_or(NO_MACHINE)?;
    crate::config::update_checks_last(|list| upsert(list, &m, |r| r.checks = Some(run)))
}

/// Vom Kühlungs-Check selbst aufgerufen (das Frontend schickt hier nichts).
pub fn save_cooling(result: CoolingResult) -> Result<(), String> {
    let m = this_machine().ok_or(NO_MACHINE)?;
    crate::config::update_checks_last(|list| upsert(list, &m, |r| r.cooling = Some(result)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::Status;

    fn run(n: usize) -> CheckRun {
        CheckRun {
            at: 1_790_000_000,
            duration_sec: 12,
            admin: false,
            findings: (0..n).map(|i| Finding::new(format!("x-{i}"), "hardware", "T", Status::Good, "v", "e")).collect(),
        }
    }

    #[test]
    fn geraete_schluessel() {
        let a = machine_key("8f2c3d4e-1111-2222-3333-444455556666").unwrap();
        assert!(is_machine_key(&a));
        assert_eq!(a, machine_key(" 8F2C3D4E-1111-2222-3333-444455556666 ").unwrap(), "Gross/Klein egal");
        assert_ne!(a, machine_key("8f2c3d4e-1111-2222-3333-444455556667").unwrap());
        assert!(!a.contains("8f2c3d4e"), "die Guid selbst steht nie in der Datei");
        assert!(machine_key("").is_none());
        assert!(machine_key("kurz").is_none());
    }

    #[test]
    fn nur_eigenes_geraet() {
        let pc1 = machine_key("aaaaaaaa-0000-0000-0000-000000000001").unwrap();
        let pc2 = machine_key("aaaaaaaa-0000-0000-0000-000000000002").unwrap();
        let list = upsert(&[], &pc1, |r| r.checks = Some(run(2)));
        assert!(find(&list, &pc1).checks.is_some());
        assert!(find(&list, &pc2).checks.is_none(), "PC 2 sieht das Ergebnis von PC 1 nie");
        let list = upsert(&list, &pc2, |r| r.checks = Some(run(1)));
        assert_eq!(list.len(), 2);
        assert_eq!(find(&list, &pc1).checks.unwrap().findings.len(), 2);
        assert_eq!(list[0].machine, pc2, "zuletzt gespeichert kommt nach vorne");
    }

    #[test]
    fn hoechstens_acht_geraete() {
        let mut list = Vec::new();
        for i in 0..12 {
            let m = machine_key(&format!("bbbbbbbb-0000-0000-0000-{i:012}")).unwrap();
            list = upsert(&list, &m, |r| r.checks = Some(run(1)));
        }
        assert_eq!(list.len(), MAX_MACHINES);
    }

    #[test]
    fn pruefung_beim_speichern() {
        assert!(check_run(&run(3)).is_ok());
        assert!(check_run(&run(MAX_FINDINGS + 1)).is_err());
        let mut r = run(1);
        r.findings[0].open = Some("cmd.exe".into());
        assert!(check_run(&r).is_err(), "unbekanntes Öffnen-Ziel");
        let mut r = run(1);
        r.findings[0].group = "netz".into();
        assert!(check_run(&r).is_err());
        let mut r = run(1);
        r.findings[0].explain = "a\nb".into();
        assert!(check_run(&r).is_err());
        let mut r = run(1);
        r.findings[0].id = "<script>".into();
        assert!(check_run(&r).is_err());
        let mut r = run(1);
        r.at = 0;
        assert!(check_run(&r).is_err());
    }

    #[test]
    fn laden_verwirft_ungueltiges() {
        let good = machine_key("cccccccc-0000-0000-0000-000000000001").unwrap();
        let list = vec![
            MachineRecord { machine: "kaputt".into(), checks: Some(run(1)), cooling: None },
            MachineRecord { machine: good.clone(), checks: Some(CheckRun { at: 5, ..run(1) }), cooling: None },
        ];
        let s = sanitize(list);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].machine, good);
        assert!(s[0].checks.is_none(), "ungültiger Lauf verworfen");
    }
}
