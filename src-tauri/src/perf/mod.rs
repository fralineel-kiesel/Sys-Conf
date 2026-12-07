//! Modul „Leistung“ (Etappe 4) – das erste Modul, das etwas am System **verändert**.
//!
//! Verbindliche Regeln (siehe CLAUDE.md, „Sicherheitsregeln fürs Schreiben“):
//! * **Die Whitelist ist die einzige Schreibstelle.** Jede veränderbare Einstellung ist ein fester
//!   Eintrag (`power::DEFS`, `visual::DEFS`, `extras::DEFS`) bzw. ein Autostart-Eintrag aus der
//!   aktuellen Liste (`startup`). Das Frontend schickt nur IDs und erlaubte Werte – nie einen
//!   Registry-Pfad, nie einen Befehl.
//! * **Erlaubte Orte:** HKCU (ohne `Policies`), `powrprof`-API, `SystemParametersInfoW` und genau
//!   zwei HKLM-Ziele (Schnellstart, HKLM-StartupApproved) – beide nur mit Adminrechten.
//!   Test `nur_erlaubte_orte` prüft das.
//! * **Snapshot zuerst:** Vor dem ersten Schreiben werden ALLE verwalteten Einstellungen gesichert
//!   (`snapshot.rs`). Klappt das nicht, wird nichts geändert.
//! * **Zurücklesen** nach jedem Schreiben; stimmt der Wert nicht, gilt der Schritt als fehlgeschlagen.
//! * Abbrechen zwischen zwei Einstellungen jederzeit möglich (der Snapshot liegt schon).
//! * Kein PowerShell, kein powercfg.exe, kein reg.exe, kein Neustart von explorer.exe.
//!
//! Aufbau: Lesen (`store.rs`, `startup.rs`) → Zustand (`PerfState`) → Planen (`plan.rs`, rein) →
//! Sheet zeigt genau diese Schritte → Ausführen (`exec.rs`) führt genau diese Schritte aus.

pub mod exec;
pub mod extras;
pub mod modes;
pub mod plan;
pub mod power;
pub mod snapshot;
pub mod startup;
pub mod store;
pub mod visual;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Werte
// ---------------------------------------------------------------------------

/// Wert einer Einstellung. Im JSON: `{"k":"bool","v":true}`, `{"k":"unset"}` …
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "k", content = "v", rename_all = "lowercase")]
pub enum PerfValue {
    Bool(bool),
    /// Sekunden (Zeitlimits, 0 = nie)
    Num(u32),
    /// GUID klein geschrieben, „xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx“
    Guid(String),
    /// Rohbytes als Hex (nur StartupApproved, 12 Bytes) – kommt nie vom Frontend
    Raw(String),
    /// Der Registry-Wert existiert nicht (Windows-Standard). Rückgängig löscht ihn wieder.
    Unset,
}

/// GUID als Zahl (wie `GUID::from_u128`) → Text.
pub fn guid_str(g: u128) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (g >> 96) as u32,
        ((g >> 80) & 0xffff) as u16,
        ((g >> 64) & 0xffff) as u16,
        ((g >> 48) & 0xffff) as u16,
        g & 0xffff_ffff_ffff
    )
}

/// Text → GUID als Zahl. Nur das genaue Format (36 Zeichen, Bindestriche an fester Stelle).
pub fn parse_guid(s: &str) -> Option<u128> {
    let b = s.as_bytes();
    if b.len() != 36 {
        return None;
    }
    let mut hex = String::with_capacity(32);
    for (i, &c) in b.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if c != b'-' {
                return None;
            }
        } else if c.is_ascii_hexdigit() {
            hex.push(c.to_ascii_lowercase() as char);
        } else {
            return None;
        }
    }
    u128::from_str_radix(&hex, 16).ok()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || s.len() > 512 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

// ---------------------------------------------------------------------------
// Whitelist-Einträge
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Power,
    Visual,
    Startup,
    Extras,
    /// Modul Einrichten (Etappe 5): Datenschutz-Schalter (nur HKCU)
    Privacy,
    /// Modul Einrichten (Etappe 5): Explorer, Taskleiste, Startmenü (nur HKCU)
    Shell,
}

/// Art der Einstellung (bestimmt erlaubte Werte und das Bedienelement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// an/aus
    Toggle,
    /// Zeitlimit aus `power::TIMEOUTS`
    Minutes,
    /// Windows-Energiemodus (drei feste GUIDs)
    Mode,
    /// Energiesparplan (nur vorhandene)
    Scheme,
    /// nur Anzeige (z. B. ClearType)
    Info,
    /// Auswahl aus festen Zahlenwerten (`Store::RegChoice`, z. B. Suche in der Taskleiste)
    Choice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    /// HKCU – nur der aktuelle Benutzer
    User,
    /// HKLM – ganzer PC (nur Schnellstart, HKLM-StartupApproved; Lesen: Richtlinien)
    Machine,
}

/// DWORD-Wert in der Registry mit festem Ein/Aus.
#[derive(Debug, Clone, Copy)]
pub struct RegValue {
    pub hive: Hive,
    pub path: &'static str,
    pub name: &'static str,
    pub on: u32,
    pub off: u32,
    /// Was Windows tut, wenn der Wert fehlt (für die Anzeige „nicht gesetzt, Standard: an“)
    pub default_on: Option<bool>,
}

/// DWORD-Wert mit mehreren festen Werten (Auswahl). `offered` darf Sys-Conf schreiben,
/// `known` kennt es zusätzlich nur zum Anzeigen/Wiederherstellen; alles andere = „nicht lesbar“.
#[derive(Debug, Clone, Copy)]
pub struct RegChoice {
    pub hive: Hive,
    pub path: &'static str,
    pub name: &'static str,
    pub offered: &'static [(u32, &'static str)],
    pub known: &'static [(u32, &'static str)],
}

impl RegChoice {
    pub fn label(&self, v: u32) -> Option<&'static str> {
        self.offered.iter().chain(self.known.iter()).find(|(x, _)| *x == v).map(|(_, l)| *l)
    }
}

/// Richtlinie, die eine Einstellung sperrt (nur gelesen!).
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    pub hive: Hive,
    pub path: &'static str,
    pub name: &'static str,
    /// Diese Werte sperren die Einstellung
    pub locks: &'static [u32],
}

/// Woher der Wert kommt und wohin er geschrieben wird.
#[derive(Debug, Clone, Copy)]
pub enum Store {
    Reg(RegValue),
    /// DWORD mit festen Zahlenwerten (nur HKCU, Etappe 5)
    RegChoice(RegChoice),
    /// `SystemParametersInfoW` mit BOOL (siehe visual.rs)
    Spi(visual::Spi),
    /// Energiemodus (powrprof, ab Windows 11)
    PowerMode { ac: bool },
    /// Aktiver Energiesparplan
    Scheme,
    /// Zeitlimit des aktiven Plans
    Timeout { ac: bool, sub: u128, setting: u128 },
}

pub struct Def {
    pub id: &'static str,
    pub group: Group,
    pub label: &'static str,
    /// Ein Satz Erklärung (Tooltip/Zeile)
    pub help: &'static str,
    pub kind: Kind,
    pub store: Store,
    /// Schreiben braucht Adminrechte
    pub admin: bool,
    /// Erst ab diesem Build vorhanden (22000 = Windows 11), 0 = immer
    pub min_build: u32,
    /// Nur zeigen, wenn ein Akku vorhanden ist (Akku-Zeilen)
    pub battery_only: bool,
    /// Wirkt erst nach erneuter Anmeldung
    pub relogin: bool,
    pub policies: &'static [Policy],
    /// Mehrere Einträge, die in der Oberfläche EINE Zeile bilden (z. B. drei Registry-Werte
    /// für „Vorgeschlagene Inhalte“) – geschrieben und gesichert wird jeder einzeln.
    pub ui_group: Option<&'static str>,
}

/// Alle festen Einträge in Anzeige- und Schreibreihenfolge (Plan vor Modus!).
/// Die Einträge des Moduls Einrichten (Etappe 5) hängen hinten an: dieselbe Whitelist, derselbe
/// Schreibweg, derselbe Snapshot – „die Whitelist wächst, die Regeln nicht“.
pub fn defs() -> impl Iterator<Item = &'static Def> {
    power::DEFS.iter().chain(visual::DEFS.iter()).chain(extras::DEFS.iter()).chain(crate::setup::settings::DEFS.iter())
}

pub fn def(id: &str) -> Option<&'static Def> {
    defs().find(|d| d.id == id)
}

// ---------------------------------------------------------------------------
// Zustand
// ---------------------------------------------------------------------------

/// Ist die Einstellung änderbar?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Avail {
    Ok,
    /// braucht Adminrechte (gerade keine)
    Admin,
    /// durch Richtlinie festgelegt
    Policy,
    /// gibt es auf diesem System nicht (Windows-Version, Funktion fehlt)
    Missing,
    /// Zustand nicht lesbar
    Unreadable,
    /// nur Anzeige (ClearType, geschützte Autostarts, unklares Format)
    Readonly,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opt {
    pub value: PerfValue,
    pub label: String,
}

/// Eine Einstellung, wie sie gerade ist (auch Autostart-Einträge).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingState {
    pub id: String,
    pub group: Group,
    pub label: String,
    pub help: String,
    pub kind: Kind,
    /// Rohwert (Unset = Registry-Wert fehlt). None = nicht lesbar.
    pub value: Option<PerfValue>,
    /// Wirksamer Wert (Unset → Standard von Windows), None = unbekannt
    pub effective: Option<PerfValue>,
    pub avail: Avail,
    /// Grund für avail ≠ ok (Tooltip/Hinweis)
    pub why: String,
    pub admin: bool,
    pub relogin: bool,
    pub win11_only: bool,
    /// Rückgängig darf diesen Wert löschen (Registry-Werte)
    pub unsettable: bool,
    pub options: Vec<Opt>,
    pub ui_group: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Caps {
    /// Windows-Energiemodus vorhanden (Windows 11, Funktionen in powrprof.dll)
    pub power_mode: bool,
    pub battery: bool,
    pub admin: bool,
    pub win11: bool,
    pub build: u32,
    /// Aktiver Plan ist „Ausgewogen“ (der Energiemodus wirkt laut Microsoft nur dort)
    pub balanced_active: bool,
    /// Ruhezustand verfügbar (Voraussetzung für Schnellstart); None = unbekannt
    pub hibernate: Option<bool>,
}

/// Lese-Ergebnis eines Speicherorts.
#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    Value(PerfValue),
    /// Funktion fehlt auf diesem System
    Missing(String),
    Error(String),
}

/// Zustand aus Whitelist-Eintrag + Lese-Ergebnis bauen (rein, getestet).
pub fn build_state(d: &Def, read: Read, caps: &Caps, locked: Option<String>, options: Vec<Opt>) -> SettingState {
    let (value, mut avail, mut why) = match read {
        Read::Value(v) => (Some(v), Avail::Ok, String::new()),
        Read::Missing(w) => (None, Avail::Missing, w),
        Read::Error(w) => (None, Avail::Unreadable, w),
    };
    if d.min_build > caps.build && avail != Avail::Missing {
        avail = Avail::Missing;
        why = "Gibt es erst ab Windows 11.".into();
    }
    let unsettable = matches!(d.store, Store::Reg(_) | Store::RegChoice(_));
    let effective = match (&value, d.store) {
        (Some(PerfValue::Unset), Store::Reg(r)) => r.default_on.map(PerfValue::Bool),
        (Some(PerfValue::Unset), Store::RegChoice(_)) => None,
        (v, _) => v.clone(),
    };
    if avail == Avail::Ok {
        if d.kind == Kind::Info {
            avail = Avail::Readonly;
            why = "Wird nur angezeigt – Sys-Conf ändert das nie.".into();
        } else if let Some(p) = locked {
            avail = Avail::Policy;
            why = p;
        } else if d.admin && !caps.admin {
            avail = Avail::Admin;
            why = "Nur mit Adminrechten änderbar.".into();
        }
    }
    SettingState {
        id: d.id.into(),
        group: d.group,
        label: d.label.into(),
        help: d.help.into(),
        kind: d.kind,
        value,
        effective,
        avail,
        why,
        admin: d.admin,
        relogin: d.relogin,
        win11_only: d.min_build >= crate::winver::WIN11_BUILD,
        unsettable,
        options,
        ui_group: d.ui_group.map(String::from),
    }
}

/// Text für einen Wert (Sheet, Ergebnis, Bericht).
pub fn value_text(s: &SettingState, v: &PerfValue) -> String {
    match v {
        PerfValue::Bool(b) if s.group == Group::Startup => if *b { "eingeschaltet" } else { "ausgeschaltet" }.into(),
        PerfValue::Bool(b) => if *b { "an" } else { "aus" }.into(),
        PerfValue::Num(n) if s.kind == Kind::Choice => match s.options.iter().find(|o| &o.value == v) {
            Some(o) => o.label.clone(),
            None => match def(&s.id).map(|d| d.store) {
                Some(Store::RegChoice(c)) => c.label(*n).map(String::from).unwrap_or_else(|| format!("Wert {n}")),
                _ => format!("Wert {n}"),
            },
        },
        PerfValue::Num(n) => power::timeout_text(*n),
        PerfValue::Guid(g) => s.options.iter().find(|o| &o.value == v).map(|o| o.label.clone()).unwrap_or_else(|| format!("unbekannt ({g})")),
        PerfValue::Raw(r) => match unhex(r).map(|b| startup::decode(Some(&b))) {
            Some(startup::Approved::Known { enabled: true, .. }) => "eingeschaltet".into(),
            Some(startup::Approved::Known { enabled: false, .. }) => "ausgeschaltet".into(),
            _ => "Zustand unklar".into(),
        },
        PerfValue::Unset if s.group == Group::Startup => "eingeschaltet (kein Eintrag)".into(),
        PerfValue::Unset => match s.effective_default() {
            Some(true) => "nicht gesetzt (Windows-Standard: an)".into(),
            Some(false) => "nicht gesetzt (Windows-Standard: aus)".into(),
            None => "nicht gesetzt (Windows-Standard)".into(),
        },
    }
}

impl SettingState {
    /// Standardwert, wenn der Registry-Wert fehlt.
    pub fn effective_default(&self) -> Option<bool> {
        def(&self.id).and_then(|d| match d.store {
            Store::Reg(r) => r.default_on,
            _ => None,
        })
    }

    /// Lässt sich die Einstellung grundsätzlich ändern (für die Modus-Erkennung)?
    pub fn comparable(&self) -> bool {
        matches!(self.avail, Avail::Ok | Avail::Admin) && self.effective.is_some()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfState {
    pub settings: Vec<SettingState>,
    pub startup: Vec<startup::StartupEntry>,
    /// Hinweise zum Autostart (z. B. Startordner im Netz nicht gelesen)
    pub startup_notes: Vec<String>,
    pub caps: Caps,
    pub modes: Vec<modes::ModeInfo>,
    /// None = „Benutzerdefiniert“
    pub current_mode: Option<modes::ModeId>,
    pub history: snapshot::HistoryInfo,
    pub drift: Vec<snapshot::Drift>,
}

/// Zeitpunkt als FILETIME (100 ns seit 1601) – für StartupApproved.
pub fn now_filetime() -> u64 {
    let unix = crate::checks::fmt::now_unix().max(0) as u64;
    (unix + 11_644_473_600) * 10_000_000
}

// ---------------------------------------------------------------------------
// Zustand lesen (für Seite, Plan, Snapshot)
// ---------------------------------------------------------------------------

/// Alles lesen, was Sys-Conf verwaltet. Nur lesen – ändert nichts.
pub fn read_all(with_history: bool) -> PerfState {
    let admin = crate::system::is_admin();
    let ver = crate::winver::get_windows_version();
    let mut caps = Caps { admin, win11: ver.is_win11, build: ver.build, battery: crate::battery::info_battery_present(), ..Caps::default() };
    let power_info = store::power_info();
    caps.power_mode = power_info.power_mode;
    caps.balanced_active = power_info.active_scheme.as_deref() == Some(power::SCHEME_BALANCED);
    caps.hibernate = power_info.hibernate;

    let mut settings = Vec::new();
    for d in defs() {
        if d.battery_only && !caps.battery {
            continue; // Desktop ohne Akku: keine Akku-Zeilen
        }
        let read = store::read(d, &power_info);
        let locked = store::policy_lock(d);
        let options = match d.store {
            Store::RegChoice(c) => c.offered.iter().map(|&(v, l)| Opt { value: PerfValue::Num(v), label: l.into() }).collect(),
            _ => power::options(d, &power_info),
        };
        settings.push(build_state(d, read, &caps, locked, options));
    }
    // Optionen, die vom gelesenen Wert abhängen (z. B. ungewöhnliches Zeitlimit „4 Min“)
    for s in settings.iter_mut() {
        power::add_current_option(s);
    }

    let listing = startup::list();
    for e in &listing.entries {
        settings.push(startup::state(e, &caps));
    }

    let current_mode = {
        let targets: Vec<_> = modes::MODES.iter().map(|&m| (m, modes::targets(m, &caps, &power_info.schemes))).collect();
        modes::detect(&targets, &settings)
    };
    let modes = modes::MODES.iter().map(|&m| modes::info(m, &caps, &power_info.schemes)).collect();
    let (history, drift) = if with_history { snapshot::history_and_drift(&settings) } else { (snapshot::HistoryInfo::default(), Vec::new()) };
    PerfState { settings, startup: listing.entries, startup_notes: listing.notes, caps, modes, current_mode, history, drift }
}

// ---------------------------------------------------------------------------
// Befehle
// ---------------------------------------------------------------------------

/// Zustand lesen (Seite öffnen, F5, Übersicht, Bericht). Ändert nichts.
#[tauri::command]
pub async fn perf_state() -> Result<PerfState, String> {
    crate::blocking(|| Ok(read_all(true))).await
}

/// Änderungen planen (Vorschau fürs Sheet). Ändert nichts.
#[tauri::command]
pub async fn perf_plan(request: plan::PlanRequest) -> Result<plan::Plan, String> {
    crate::blocking(move || exec::make_plan(request)).await
}

/// Den zuletzt gezeigten Plan ausführen – das Frontend schickt nur dessen ID.
#[tauri::command]
pub async fn perf_apply(app: tauri::AppHandle, plan_id: u64) -> Result<exec::ApplyResult, String> {
    crate::blocking(move || exec::apply(&app, plan_id)).await
}

/// Zwischen zwei Einstellungen anhalten (bereits Geschriebenes bleibt, Snapshot liegt).
#[tauri::command]
pub fn perf_cancel() {
    exec::cancel();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_hin_und_zurueck() {
        let g = 0x381b4222_f694_41f0_9685_ff5bb260df2e_u128;
        assert_eq!(guid_str(g), "381b4222-f694-41f0-9685-ff5bb260df2e");
        assert_eq!(parse_guid("381B4222-F694-41F0-9685-FF5BB260DF2E"), Some(g));
        assert_eq!(guid_str(0), "00000000-0000-0000-0000-000000000000");
        assert_eq!(parse_guid("381b4222f69441f09685ff5bb260df2e"), None);
        assert_eq!(parse_guid("381b4222-f694-41f0-9685-ff5bb260df2g"), None);
        assert_eq!(parse_guid("{381b4222-f694-41f0-9685-ff5bb260df2}"), None);
    }

    #[test]
    fn hex_hin_und_zurueck() {
        assert_eq!(hex(&[0x02, 0x00, 0xff]), "0200ff");
        assert_eq!(unhex("0200ff"), Some(vec![2, 0, 255]));
        assert_eq!(unhex("020"), None);
        assert_eq!(unhex("zz"), None);
    }

    #[test]
    fn whitelist_ids_eindeutig_und_sauber() {
        let ids: Vec<_> = defs().map(|d| d.id).collect();
        for (i, id) in ids.iter().enumerate() {
            assert!(!ids[..i].contains(id), "doppelt: {id}");
            assert!(id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_'), "{id}");
            assert!(!id.starts_with("startup:"), "startup: ist für Autostart-Einträge reserviert");
        }
        assert!(def("power.scheme").is_some());
        assert!(def("gibts.nicht").is_none());
    }

    #[test]
    fn plan_steht_vor_dem_modus() {
        // Erst den Plan umstellen, dann den Modus (der Modus wirkt nur mit „Ausgewogen“)
        let ids: Vec<_> = defs().map(|d| d.id).collect();
        let pos = |id| ids.iter().position(|x| *x == id).unwrap();
        assert!(pos("power.scheme") < pos("power.mode.ac"));
        assert!(pos("power.scheme") < pos("power.mode.dc"));
    }

    /// Sicherheitsregel 3: nur HKCU (ohne Policies) und genau zwei HKLM-Ziele mit Adminpflicht.
    #[test]
    fn nur_erlaubte_orte() {
        for d in defs() {
            if let Store::RegChoice(c) = d.store {
                assert!(!c.path.to_ascii_lowercase().contains("policies"), "{}: nie in Policies schreiben", d.id);
                assert_eq!(c.hive, Hive::User, "{}: Auswahl-Werte nur unter HKCU", d.id);
                assert!(!d.admin, "{}", d.id);
            }
            if let Store::Reg(r) = d.store {
                assert!(!r.path.to_ascii_lowercase().contains("policies"), "{}: nie in Policies schreiben", d.id);
                match r.hive {
                    Hive::User => {}
                    Hive::Machine => {
                        assert_eq!(r.path, power::FASTSTART_PATH, "{}: einziges HKLM-Ziel der Whitelist ist der Schnellstart", d.id);
                        assert!(d.admin, "{}: HKLM nur mit Adminrechten", d.id);
                    }
                }
            }
            for p in d.policies {
                assert!(p.path.to_ascii_lowercase().contains("policies"), "{}: Richtlinien liegen unter Policies", d.id);
            }
        }
        // Das zweite HKLM-Ziel: StartupApproved (nur Autostart-Quellen „Alle Benutzer“, mit Admin)
        for src in startup::Source::ALL {
            if src.machine() {
                assert!(src.admin());
                assert!(src.approved_path().contains(r"Explorer\StartupApproved"));
            }
        }
    }

    fn caps(admin: bool) -> Caps {
        Caps { admin, build: 26100, win11: true, ..Caps::default() }
    }

    #[test]
    fn zustand_aus_lesewert() {
        let d = def("extras.gamemode").unwrap();
        let s = build_state(d, Read::Value(PerfValue::Unset), &caps(false), None, vec![]);
        assert_eq!(s.avail, Avail::Ok);
        assert_eq!(s.effective, Some(PerfValue::Bool(true)), "fehlt = Windows-Standard an");
        assert!(value_text(&s, &PerfValue::Unset).contains("Standard: an"));
        assert!(s.unsettable);
        // Windows 10: nur Windows 11
        let s = build_state(d, Read::Value(PerfValue::Bool(true)), &Caps { build: 19045, ..caps(true) }, None, vec![]);
        assert_eq!(s.avail, Avail::Missing);
        assert!(s.win11_only);
        // Richtlinie vor Admin
        let f = def("power.faststart").unwrap();
        let s = build_state(f, Read::Value(PerfValue::Bool(true)), &caps(false), Some("Durch Richtlinie festgelegt".into()), vec![]);
        assert_eq!(s.avail, Avail::Policy);
        let s = build_state(f, Read::Value(PerfValue::Bool(true)), &caps(false), None, vec![]);
        assert_eq!(s.avail, Avail::Admin);
        let s = build_state(f, Read::Value(PerfValue::Bool(true)), &caps(true), None, vec![]);
        assert_eq!(s.avail, Avail::Ok);
        // nicht lesbar
        let s = build_state(f, Read::Error("x".into()), &caps(true), None, vec![]);
        assert_eq!(s.avail, Avail::Unreadable);
        assert_eq!(s.value, None);
        // nur Anzeige
        let c = def("visual.fontsmoothing").unwrap();
        assert_eq!(build_state(c, Read::Value(PerfValue::Bool(true)), &caps(true), None, vec![]).avail, Avail::Readonly);
    }
}
