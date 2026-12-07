//! Snapshots und Verlauf – das Kernstück von „Rückgängig“.
//!
//! * Vor jeder Änderung werden **alle** verwalteten Einstellungen gesichert (nicht nur die
//!   geänderten), inklusive „nicht gesetzt“ (`PerfValue::Unset`), damit Rückgängig Werte wieder
//!   löschen kann.
//! * Datei: `perf-history.json` im Datenordner (portabel `Sys-Conf-Daten`, sonst `%APPDATA%\Sys-Conf`),
//!   versioniertes Format (`format`), atomar geschrieben (Temp-Datei im selben Ordner → umbenennen)
//!   und danach zurückgelesen. Klappt das nicht, wird nichts geändert.
//! * Kaputte Datei → wird als `.bak` beiseitegelegt, Verlauf leer, nie ein Absturz.
//!   Zu neue Datei (neueres Format) → wird nicht überschrieben; Anwenden ist dann nicht möglich.
//! * **Gebunden an Gerät und Windows-Benutzer:** Schlüssel = gekürzter SHA-256 aus MachineGuid und
//!   Benutzer-SID (nie im Klartext). Snapshots eines anderen PCs oder Benutzers (USB-Stick!) werden
//!   **ausgeblendet** – nur ihre Anzahl wird genannt. Begründung: Ein fremder Snapshot ist nie
//!   wiederherstellbar; ihn ohne Knopf aufzulisten, verwirrt nur und verrät nebenbei, was auf
//!   anderen PCs geändert wurde.
//! * Höchstens `MAX_PER_OWNER` (10) Snapshots pro Gerät/Benutzer, insgesamt `MAX_TOTAL`.
//! * Kein Windows-Wiederherstellungspunkt, keine Registry-Sicherung: Sys-Conf merkt sich nur die
//!   Einstellungen, die es selbst ändern kann.

use super::{value_text, PerfValue, SettingState};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

pub const FORMAT: u32 = 1;
pub const FILE_NAME: &str = "perf-history.json";
pub const MAX_PER_OWNER: usize = 10;
pub const MAX_TOTAL: usize = 40;
const MAX_ITEMS: usize = 3000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapItem {
    pub id: String,
    pub value: PerfValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    /// Unix-Sekunden
    pub at: i64,
    pub label: String,
    /// Gerät + Benutzer (Hash)
    pub owner: String,
    /// Zustand VOR der Änderung
    pub items: Vec<SnapItem>,
    /// Was Sys-Conf danach gesetzt hat (für „Seit der letzten Änderung wurde etwas anders eingestellt“)
    #[serde(default)]
    pub after: Option<Vec<SnapItem>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryFile {
    pub format: u32,
    pub snapshots: Vec<Snapshot>,
}

impl Default for HistoryFile {
    fn default() -> Self {
        HistoryFile { format: FORMAT, snapshots: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Loaded {
    Ok(HistoryFile),
    Missing,
    Corrupt(String),
    TooNew(u32),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapInfo {
    pub id: String,
    pub at: i64,
    pub label: String,
    /// Anzahl gesicherter Einstellungen
    pub items: usize,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryInfo {
    /// Snapshots dieses Geräts/Benutzers, neueste zuerst
    pub entries: Vec<SnapInfo>,
    /// ausgeblendete Snapshots anderer PCs/Benutzer
    pub hidden_foreign: usize,
    /// Hinweis (kaputte/zu neue Datei, Gerät nicht erkennbar)
    pub notice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drift {
    pub id: String,
    pub label: String,
    /// was Sys-Conf gesetzt hatte
    pub expected: String,
    /// was jetzt eingestellt ist
    pub now: String,
}

// ---------------------------------------------------------------------------
// Gerät + Benutzer
// ---------------------------------------------------------------------------

/// Schlüssel aus MachineGuid und Benutzer-SID (SHA-256 mit festem Präfix, gekürzt).
pub fn owner_key(machine_guid: &str, sid: &str) -> Option<String> {
    let g = machine_guid.trim();
    let s = sid.trim().to_ascii_uppercase();
    if g.len() < 8 || g.len() > 64 || !s.starts_with("S-1-") || s.len() > 200 {
        return None;
    }
    let digest = crate::sha256::digest(format!("sys-conf-perf:{}:{s}", g.to_ascii_lowercase()).as_bytes());
    Some(crate::sha256::hex(&digest)[..32].to_string())
}

pub fn is_owner_key(k: &str) -> bool {
    k.len() == 32 && k.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

// ---------------------------------------------------------------------------
// Format (rein, getestet)
// ---------------------------------------------------------------------------

fn clean(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(char::is_control)
}

fn valid_value(v: &PerfValue) -> bool {
    match v {
        PerfValue::Guid(g) => super::parse_guid(g).is_some(),
        PerfValue::Raw(h) => h.len() <= 512 && (h.is_empty() || super::unhex(h).is_some()),
        _ => true,
    }
}

fn valid_items(items: &[SnapItem]) -> bool {
    items.len() <= MAX_ITEMS && items.iter().all(|i| !i.id.is_empty() && clean(&i.id, 300) && valid_value(&i.value))
}

/// Strenge Prüfung beim Laden: Ungültiges wird verworfen, nicht repariert.
pub fn valid(s: &Snapshot) -> bool {
    let id_ok = !s.id.is_empty() && s.id.len() <= 40 && s.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    id_ok
        && is_owner_key(&s.owner)
        && s.at > 1_600_000_000
        && !s.label.is_empty()
        && clean(&s.label, 160)
        && valid_items(&s.items)
        && s.after.as_ref().map_or(true, |a| valid_items(a))
}

pub fn parse(text: &str) -> Loaded {
    let raw: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return Loaded::Corrupt(format!("Verlauf nicht lesbar: {e}")),
    };
    let Some(format) = raw.get("format").and_then(|f| f.as_u64()) else {
        return Loaded::Corrupt("Verlauf ohne Formatangabe.".into());
    };
    if format > u64::from(FORMAT) {
        return Loaded::TooNew(format.min(u64::from(u32::MAX)) as u32);
    }
    if format != u64::from(FORMAT) {
        return Loaded::Corrupt(format!("Unbekanntes Format {format}."));
    }
    // Einzelne kaputte Snapshots verwerfen, den Rest behalten
    let list = raw.get("snapshots").and_then(|s| s.as_array()).cloned().unwrap_or_default();
    let snapshots = list.into_iter().filter_map(|v| serde_json::from_value::<Snapshot>(v).ok()).filter(valid).collect();
    Loaded::Ok(HistoryFile { format: FORMAT, snapshots })
}

/// Neuer Snapshot vorne; höchstens 10 pro Gerät/Benutzer, insgesamt `MAX_TOTAL`.
pub fn add(mut file: HistoryFile, snap: Snapshot) -> HistoryFile {
    let owner = snap.owner.clone();
    file.snapshots.retain(|s| s.id != snap.id);
    file.snapshots.insert(0, snap);
    let mut seen = 0;
    file.snapshots.retain(|s| {
        if s.owner != owner {
            return true;
        }
        seen += 1;
        seen <= MAX_PER_OWNER
    });
    file.snapshots.sort_by_key(|s| std::cmp::Reverse(s.at));
    file.snapshots.truncate(MAX_TOTAL);
    file
}

/// Nur die Snapshots dieses Geräts/Benutzers (neueste zuerst) – nie die eines anderen PCs.
pub fn own<'a>(file: &'a HistoryFile, owner: &str) -> Vec<&'a Snapshot> {
    let mut v: Vec<&Snapshot> = file.snapshots.iter().filter(|s| s.owner == owner).collect();
    v.sort_by_key(|s| std::cmp::Reverse(s.at));
    v
}

pub fn find<'a>(file: &'a HistoryFile, owner: &str, id: &str) -> Option<&'a Snapshot> {
    file.snapshots.iter().find(|s| s.owner == owner && s.id == id)
}

pub fn info(file: &HistoryFile, owner: &str) -> HistoryInfo {
    let mine = own(file, owner);
    HistoryInfo {
        entries: mine.iter().map(|s| SnapInfo { id: s.id.clone(), at: s.at, label: s.label.clone(), items: s.items.len() }).collect(),
        hidden_foreign: file.snapshots.len() - mine.len(),
        notice: None,
    }
}

/// Alle verwalteten Einstellungen sichern (nicht nur die geänderten). Nur-Anzeige-Werte nicht.
pub fn capture(states: &[SettingState]) -> Vec<SnapItem> {
    states
        .iter()
        .filter(|s| s.kind != super::Kind::Info)
        .filter_map(|s| s.value.clone().map(|value| SnapItem { id: s.id.clone(), value }))
        .collect()
}

/// Abweichungen seit dem letzten Anwenden: was Sys-Conf gesetzt hatte vs. was jetzt ist.
pub fn drift(after: &[SnapItem], states: &[SettingState]) -> Vec<Drift> {
    let mut out = Vec::new();
    for item in after {
        match states.iter().find(|s| s.id == item.id) {
            Some(s) => {
                let Some(now) = &s.value else { continue }; // nicht lesbar → keine Aussage
                if now != &item.value {
                    out.push(Drift { id: s.id.clone(), label: s.label.clone(), expected: value_text(s, &item.value), now: value_text(s, now) });
                }
            }
            None => {
                let label = super::startup::parse_id(&item.id).map(|(_, n)| n.to_string()).unwrap_or_else(|| item.id.clone());
                out.push(Drift { id: item.id.clone(), label, expected: "von Sys-Conf gesetzt".into(), now: "gibt es nicht mehr".into() });
            }
        }
    }
    out
}

pub fn new_id(at: i64) -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    format!("{at}-{:04x}", n & 0xffff)
}

// ---------------------------------------------------------------------------
// Datei
// ---------------------------------------------------------------------------

static FILE_LOCK: Mutex<()> = Mutex::new(());

pub fn load(dir: &Path) -> Loaded {
    match std::fs::read_to_string(dir.join(FILE_NAME)) {
        Ok(t) => parse(&t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::Missing,
        Err(e) => Loaded::Corrupt(format!("Verlauf nicht lesbar: {e}")),
    }
}

/// Atomar schreiben und zurücklesen. Err = nicht sicher gespeichert.
fn save(dir: &Path, file: &HistoryFile, must_contain: &str) -> Result<(), String> {
    use std::io::Write;
    let target = dir.join(FILE_NAME);
    let tmp = dir.join(format!("{FILE_NAME}.tmp"));
    let json = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    let written = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(json.as_bytes())?;
        f.sync_all()?; // wirklich auf die Platte, bevor umbenannt wird
        drop(f);
        std::fs::rename(&tmp, &target)
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Datei konnte nicht geschrieben werden: {e}"));
    }
    // Zurücklesen: Erst wenn der neue Snapshot wirklich drin steht, gilt er als gesichert.
    match load(dir) {
        Loaded::Ok(f) if f.snapshots.iter().any(|s| s.id == must_contain) => Ok(()),
        _ => Err("Die Sicherung liess sich nach dem Schreiben nicht wieder lesen.".into()),
    }
}

/// Neuen Snapshot sichern. Err = **nichts ändern**.
pub fn write_snapshot(dir: &Path, snap: Snapshot) -> Result<(), String> {
    let _g = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !valid(&snap) {
        return Err("Interner Fehler: Sicherung ungültig.".into());
    }
    let file = match load(dir) {
        Loaded::Ok(f) => f,
        Loaded::Missing => HistoryFile::default(),
        Loaded::TooNew(v) => return Err(format!("Der Verlauf stammt von einer neueren Sys-Conf-Version (Format {v}) und wird nicht überschrieben.")),
        Loaded::Corrupt(_) => {
            // Kaputte Datei beiseitelegen (wie config.json), dann neu anfangen
            let _ = std::fs::rename(dir.join(FILE_NAME), dir.join(format!("{FILE_NAME}.bak")));
            HistoryFile::default()
        }
    };
    let id = snap.id.clone();
    save(dir, &add(file, snap), &id)
}

/// Nach dem Anwenden festhalten, was Sys-Conf gesetzt hat (für die Abweichungs-Erkennung).
/// Scheitert das, bleibt nur die Erkennung aus – der Snapshot selbst ist schon sicher.
pub fn set_after(dir: &Path, id: &str, after: Vec<SnapItem>) -> Result<(), String> {
    let _g = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Loaded::Ok(mut file) = load(dir) else { return Err("Verlauf nicht lesbar.".into()) };
    let Some(s) = file.snapshots.iter_mut().find(|s| s.id == id) else { return Err("Snapshot fehlt.".into()) };
    s.after = Some(after);
    save(dir, &file, id)
}

// ---------------------------------------------------------------------------
// Für die Seite
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub fn this_owner() -> Option<String> {
    use crate::winreg::{read_string, Root};
    let guid = read_string(Root::LocalMachine, r"SOFTWARE\Microsoft\Cryptography", "MachineGuid").ok().flatten()?;
    owner_key(&guid, &user_sid()?)
}

#[cfg(not(windows))]
pub fn this_owner() -> Option<String> {
    None
}

/// SID des Benutzers, unter dem Sys-Conf läuft (Token des eigenen Prozesses).
#[cfg(windows)]
fn user_sid() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: Pseudo-Handle des eigenen Prozesses; token wird unten geschlossen.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let mut buf = vec![0u64; 64]; // 512 Bytes, ausgerichtet – reicht für TOKEN_USER + SID
    let mut len = 0u32;
    // SAFETY: buf hat die angegebene Grösse in Bytes.
    let ok = unsafe { GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut len) };
    // SAFETY: token stammt von OpenProcessToken.
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return None;
    }
    // SAFETY: buf enthält jetzt ein TOKEN_USER; die SID zeigt in buf hinein.
    let sid = unsafe { (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid };
    let mut s: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: sid ist gültig, s wird von der Funktion angelegt und mit LocalFree freigegeben.
    if unsafe { ConvertSidToStringSidW(sid, &mut s) } == 0 {
        return None;
    }
    // SAFETY: s ist ein gültiger, nullterminierter String.
    let text = unsafe { crate::winutil::from_wide_ptr(s) };
    // SAFETY: von ConvertSidToStringSidW angelegt.
    unsafe { LocalFree(s.cast()) };
    Some(text)
}

pub fn data_dir() -> Result<std::path::PathBuf, String> {
    crate::paths::data_dir()
}

/// Verlauf (nur eigene) und Abweichungen seit dem letzten Anwenden – nur lesen.
pub fn history_and_drift(states: &[SettingState]) -> (HistoryInfo, Vec<Drift>) {
    let Some(owner) = this_owner() else {
        return (HistoryInfo { notice: Some("Gerät oder Benutzer lässt sich nicht erkennen – ohne Sicherung ändert Sys-Conf nichts.".into()), ..Default::default() }, Vec::new());
    };
    let dir = match data_dir() {
        Ok(d) => d,
        Err(e) => return (HistoryInfo { notice: Some(e), ..Default::default() }, Vec::new()),
    };
    match load(&dir) {
        Loaded::Ok(f) => {
            let info = info(&f, &owner);
            let drift = own(&f, &owner).first().and_then(|s| s.after.as_ref()).map(|a| drift(a, states)).unwrap_or_default();
            (info, drift)
        }
        Loaded::Missing => (HistoryInfo::default(), Vec::new()),
        Loaded::Corrupt(_) => (HistoryInfo { notice: Some("Der Verlauf war beschädigt und wird beim nächsten Anwenden neu angelegt (alte Datei als .bak).".into()), ..Default::default() }, Vec::new()),
        Loaded::TooNew(_) => (HistoryInfo { notice: Some("Der Verlauf stammt von einer neueren Sys-Conf-Version – Änderungen sind mit dieser Version nicht möglich.".into()), ..Default::default() }, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf::{build_state, def, Caps, Read};

    fn owner(n: u8) -> String {
        owner_key(&format!("aaaaaaaa-0000-0000-0000-00000000000{n}"), "S-1-5-21-1-2-3-1001").unwrap()
    }

    fn snap(id: &str, at: i64, own: &str) -> Snapshot {
        Snapshot {
            id: id.into(),
            at,
            label: "Modus Leistung angewendet".into(),
            owner: own.into(),
            items: vec![
                SnapItem { id: "visual.dropshadow".into(), value: PerfValue::Bool(true) },
                SnapItem { id: "visual.transparency".into(), value: PerfValue::Unset },
                SnapItem { id: "startup:hkcu:Spotify".into(), value: PerfValue::Raw("030000000000000000000000".into()) },
                SnapItem { id: "power.scheme".into(), value: PerfValue::Guid("381b4222-f694-41f0-9685-ff5bb260df2e".into()) },
            ],
            after: None,
        }
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sysconf-perf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn geraete_und_benutzer_schluessel() {
        let a = owner_key("8f2c3d4e-1111-2222-3333-444455556666", "S-1-5-21-1-2-3-1001").unwrap();
        assert!(is_owner_key(&a));
        assert_ne!(a, owner_key("8f2c3d4e-1111-2222-3333-444455556666", "S-1-5-21-1-2-3-1002").unwrap(), "anderer Benutzer");
        assert_ne!(a, owner_key("8f2c3d4e-1111-2222-3333-444455556667", "S-1-5-21-1-2-3-1001").unwrap(), "anderer PC");
        assert!(!a.contains("8f2c3d4e") && !a.contains("1001"), "nie im Klartext");
        assert_eq!(Some(a.clone()), owner_key(" 8F2C3D4E-1111-2222-3333-444455556666 ", "s-1-5-21-1-2-3-1001"), "Gross/Klein egal");
        assert!(owner_key("kurz", "S-1-5-21").is_none());
        assert!(owner_key("8f2c3d4e-1111-2222-3333-444455556666", "Benutzer").is_none());
    }

    #[test]
    fn hin_und_zurueck_inklusive_nicht_gesetzt() {
        let dir = temp_dir("roundtrip");
        let s = snap("1790000000-0001", 1_790_000_000, &owner(1));
        write_snapshot(&dir, s.clone()).unwrap();
        let Loaded::Ok(f) = load(&dir) else { panic!() };
        assert_eq!(f.snapshots, vec![s.clone()]);
        assert!(f.snapshots[0].items.iter().any(|i| i.value == PerfValue::Unset), "„nicht gesetzt“ bleibt erhalten");
        assert!(!dir.join(format!("{FILE_NAME}.tmp")).exists(), "keine Temp-Datei übrig");
        set_after(&dir, &s.id, vec![SnapItem { id: "visual.dropshadow".into(), value: PerfValue::Bool(false) }]).unwrap();
        let Loaded::Ok(f) = load(&dir) else { panic!() };
        assert_eq!(f.snapshots[0].after.as_ref().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nicht_schreibbar_gibt_fehler() {
        // Ordner existiert nicht → Fehler (exec.rs ändert dann nichts, siehe exec::tests)
        let dir = std::env::temp_dir().join(format!("sysconf-perf-gibtsnicht-{}", std::process::id())).join("tief");
        assert!(write_snapshot(&dir, snap("1790000000-0002", 1_790_000_000, &owner(1))).is_err());
    }

    #[test]
    fn kaputte_und_zu_neue_datei() {
        assert!(matches!(parse("{kaputt"), Loaded::Corrupt(_)));
        assert!(matches!(parse("{\"snapshots\":[]}"), Loaded::Corrupt(_)));
        assert_eq!(parse("{\"format\":2,\"snapshots\":[]}"), Loaded::TooNew(2));
        assert_eq!(parse("{\"format\":1,\"snapshots\":[]}"), Loaded::Ok(HistoryFile::default()));
        // einzelne ungültige Snapshots verwerfen
        let mut bad = snap("x", 1_790_000_000, "nichtgueltig");
        bad.owner = "nichtgueltig".into();
        let good = snap("1790000000-0003", 1_790_000_000, &owner(1));
        let text = serde_json::to_string(&HistoryFile { format: 1, snapshots: vec![bad, good.clone()] }).unwrap();
        assert_eq!(parse(&text), Loaded::Ok(HistoryFile { format: 1, snapshots: vec![good] }));
        // kaputte Datei: wird beiseitegelegt, neuer Snapshot geht
        let dir = temp_dir("corrupt");
        std::fs::write(dir.join(FILE_NAME), "{kaputt").unwrap();
        write_snapshot(&dir, snap("1790000000-0004", 1_790_000_000, &owner(1))).unwrap();
        assert!(dir.join(format!("{FILE_NAME}.bak")).exists());
        // zu neue Datei: wird nie überschrieben → kein Snapshot → keine Änderung
        std::fs::write(dir.join(FILE_NAME), "{\"format\":9,\"snapshots\":[]}").unwrap();
        assert!(write_snapshot(&dir, snap("1790000000-0005", 1_790_000_000, &owner(1))).is_err());
        assert!(std::fs::read_to_string(dir.join(FILE_NAME)).unwrap().contains("\"format\":9"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verlauf_hoechstens_zehn() {
        let mut f = HistoryFile::default();
        for i in 0..14 {
            f = add(f, snap(&format!("{}-0001", 1_790_000_000 + i), 1_790_000_000 + i, &owner(1)));
        }
        assert_eq!(own(&f, &owner(1)).len(), MAX_PER_OWNER);
        assert_eq!(own(&f, &owner(1))[0].at, 1_790_000_013, "neueste zuerst, älteste fliegen raus");
        // andere PCs bleiben unberührt, Gesamtgrenze gilt trotzdem
        for p in 2..7 {
            for i in 0..10 {
                f = add(f, snap(&format!("{}-{p:04}", 1_790_000_100 + i), 1_790_000_100 + i, &owner(p)));
            }
        }
        assert!(f.snapshots.len() <= MAX_TOTAL);
    }

    #[test]
    fn anderer_pc_nie_wiederherstellbar() {
        let mut f = HistoryFile::default();
        f = add(f, snap("1790000000-0001", 1_790_000_000, &owner(1)));
        f = add(f, snap("1790000001-0001", 1_790_000_001, &owner(2)));
        assert!(find(&f, &owner(2), "1790000000-0001").is_none(), "Snapshot von PC 1 auf PC 2 nicht auffindbar");
        let i = info(&f, &owner(2));
        assert_eq!(i.entries.len(), 1);
        assert_eq!(i.hidden_foreign, 1, "nur die Anzahl wird genannt");
    }

    #[test]
    fn abweichung_erkennen() {
        let c = Caps { build: 26100, ..Caps::default() };
        let states = vec![
            build_state(def("visual.dropshadow").unwrap(), Read::Value(PerfValue::Bool(true)), &c, None, vec![]),
            build_state(def("visual.transparency").unwrap(), Read::Value(PerfValue::Bool(false)), &c, None, vec![]),
            build_state(def("visual.minmax").unwrap(), Read::Error("x".into()), &c, None, vec![]),
        ];
        let after = vec![
            SnapItem { id: "visual.dropshadow".into(), value: PerfValue::Bool(false) },
            SnapItem { id: "visual.transparency".into(), value: PerfValue::Bool(false) },
            SnapItem { id: "visual.minmax".into(), value: PerfValue::Bool(false) },
            SnapItem { id: "startup:hkcu:Weg".into(), value: PerfValue::Raw("030000000000000000000000".into()) },
        ];
        let d = drift(&after, &states);
        assert_eq!(d.len(), 2, "unverändert und nicht lesbar zählen nicht");
        assert_eq!(d[0].id, "visual.dropshadow");
        assert_eq!((d[0].expected.as_str(), d[0].now.as_str()), ("aus", "an"));
        assert_eq!(d[1].label, "Weg");
    }

    #[test]
    fn sicherung_ohne_anzeige_werte() {
        let c = Caps { build: 26100, ..Caps::default() };
        let states = vec![
            build_state(def("visual.fontsmoothing").unwrap(), Read::Value(PerfValue::Bool(true)), &c, None, vec![]),
            build_state(def("visual.transparency").unwrap(), Read::Value(PerfValue::Unset), &c, None, vec![]),
            build_state(def("visual.minmax").unwrap(), Read::Error("x".into()), &c, None, vec![]),
        ];
        let items = capture(&states);
        assert_eq!(items, vec![SnapItem { id: "visual.transparency".into(), value: PerfValue::Unset }]);
    }
}
