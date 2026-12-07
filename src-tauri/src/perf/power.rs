//! Karte „Energie“: Energiemodus, Energiesparplan, Zeitlimits, Schnellstart.
//!
//! Quellen (alle dokumentiert, ohne powercfg.exe/PowerShell):
//! * Energiemodus: `PowerGet/SetUserConfiguredACPowerMode` / `…DCPowerMode` (powrprof.h, Mindestversion
//!   Windows 11) – **dynamisch geladen**, damit Sys-Conf unter Windows 10 trotzdem startet.
//!   Die drei GUIDs stehen so in der Microsoft-Doku dieser Funktionen.
//!   Laut Microsoft („Customize the Windows performance power slider“) wirkt der Modus nur, wenn der
//!   Plan „Ausgewogen“ (oder ein davon abgeleiteter Plan) aktiv ist.
//! * Plan: `PowerGetActiveScheme`, `PowerEnumerate`, `PowerSetActiveScheme`. Sys-Conf legt keine Pläne
//!   an und löscht keine (kein „Ultimative Leistung“).
//! * Zeitlimits: `PowerRead/Write{AC,DC}ValueIndex` auf dem aktiven Plan, danach `PowerSetActiveScheme`
//!   (laut Doku nötig, damit die Änderung am aktiven Plan wirkt). Untergruppen-/Einstellungs-GUIDs aus
//!   dem Windows SDK (winnt.h, in windows-sys: GUID_VIDEO_SUBGROUP, GUID_VIDEO_POWERDOWN_TIMEOUT,
//!   GUID_SLEEP_SUBGROUP, GUID_STANDBY_TIMEOUT).
//! * Richtlinien: `PowerSettingAccessCheck` (meldet ERROR_ACCESS_DISABLED_BY_POLICY).
//! * Schnellstart: `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power\HiberbootEnabled`
//!   (Microsoft-Doku „Hibernate Once/Resume Many“), Richtlinie „Require use of fast startup“
//!   (`HKLM\Software\Policies\Microsoft\Windows\System\HiberbootEnabled` = 1 erzwingt ihn).

use super::{Def, Group, Hive, Kind, Opt, PerfValue, Policy, RegValue, SettingState, Store};

// --- GUIDs -------------------------------------------------------------------------------

/// Energiemodi (Microsoft-Doku zu PowerSetUserConfiguredACPowerMode)
pub const MODE_EFFICIENCY: &str = "961cc777-2547-4f9d-8174-7d86181b8a7a";
pub const MODE_BALANCED: &str = "00000000-0000-0000-0000-000000000000";
pub const MODE_PERFORMANCE: &str = "ded574b5-45a0-4f42-8737-46345c09c238";

/// Energiesparpläne von Windows (winnt.h: GUID_TYPICAL_POWER_SAVINGS, GUID_MAX_POWER_SAVINGS,
/// GUID_MIN_POWER_SAVINGS). Nur für hübsche Namen und den Rückfall unter Windows 10.
pub const SCHEME_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const SCHEME_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
pub const SCHEME_HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

/// winnt.h: GUID_VIDEO_SUBGROUP / GUID_VIDEO_POWERDOWN_TIMEOUT
pub const VIDEO_SUBGROUP: u128 = 0x7516b95f_f776_4464_8c53_06167f40cc99;
pub const VIDEO_TIMEOUT: u128 = 0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e;
/// winnt.h: GUID_SLEEP_SUBGROUP / GUID_STANDBY_TIMEOUT
pub const SLEEP_SUBGROUP: u128 = 0x238c9fa8_0aad_41ed_83f4_97be242c8f20;
pub const STANDBY_TIMEOUT: u128 = 0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da;

pub const FASTSTART_PATH: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Power";

/// Erlaubte Zeitlimits in Sekunden (0 = nie): 1, 2, 3, 5, 10, 15, 20, 30 Min, 1, 2, 3 Std
pub const TIMEOUTS: [u32; 12] = [60, 120, 180, 300, 600, 900, 1200, 1800, 3600, 7200, 10800, 0];
/// Rückgängig darf auch ungewöhnliche Werte zurückschreiben, aber nichts Absurdes (max. 7 Tage).
pub const TIMEOUT_RESTORE_MAX: u32 = 7 * 86_400;

pub const MODES: [(&str, &str); 3] = [(MODE_EFFICIENCY, "Beste Energieeffizienz"), (MODE_BALANCED, "Ausgewogen"), (MODE_PERFORMANCE, "Beste Leistung")];

const NONE: &[Policy] = &[];

const fn timeout(id: &'static str, label: &'static str, help: &'static str, ac: bool, sub: u128, setting: u128) -> Def {
    Def {
        id,
        group: Group::Power,
        label,
        help,
        kind: Kind::Minutes,
        store: Store::Timeout { ac, sub, setting },
        admin: false,
        min_build: 0,
        battery_only: !ac,
        relogin: false,
        policies: NONE,
        ui_group: None,
    }
}

const fn mode(id: &'static str, label: &'static str, ac: bool) -> Def {
    Def {
        id,
        group: Group::Power,
        label,
        help: "Windows-Energiemodus (Einstellungen → System → Energie). Wirkt laut Microsoft nur mit dem Plan „Ausgewogen“.",
        kind: Kind::Mode,
        store: Store::PowerMode { ac },
        admin: false,
        min_build: crate::winver::WIN11_BUILD,
        battery_only: !ac,
        relogin: false,
        policies: NONE,
        ui_group: None,
    }
}

/// Reihenfolge = Schreibreihenfolge: erst der Plan, dann der Modus.
pub const DEFS: &[Def] = &[
    Def {
        id: "power.scheme",
        group: Group::Power,
        label: "Energiesparplan",
        help: "Aktiver Plan von Windows (Systemsteuerung → Energieoptionen). Sys-Conf wählt nur unter vorhandenen Plänen, legt keine an und löscht keine.",
        kind: Kind::Scheme,
        store: Store::Scheme,
        admin: false,
        min_build: 0,
        battery_only: false,
        relogin: false,
        policies: NONE,
        ui_group: None,
    },
    mode("power.mode.ac", "Energiemodus am Netz", true),
    mode("power.mode.dc", "Energiemodus im Akkubetrieb", false),
    timeout("power.display.ac", "Bildschirm ausschalten nach (Netz)", "Gilt für den aktiven Energiesparplan.", true, VIDEO_SUBGROUP, VIDEO_TIMEOUT),
    timeout("power.display.dc", "Bildschirm ausschalten nach (Akku)", "Gilt für den aktiven Energiesparplan.", false, VIDEO_SUBGROUP, VIDEO_TIMEOUT),
    timeout("power.sleep.ac", "Standby (Energie sparen) nach (Netz)", "Gilt für den aktiven Energiesparplan.", true, SLEEP_SUBGROUP, STANDBY_TIMEOUT),
    timeout("power.sleep.dc", "Standby (Energie sparen) nach (Akku)", "Gilt für den aktiven Energiesparplan.", false, SLEEP_SUBGROUP, STANDBY_TIMEOUT),
    Def {
        id: "power.faststart",
        group: Group::Power,
        label: "Schnellstart",
        help: "Schnellstart lässt „Herunterfahren“ den Rechner nicht ganz zurücksetzen. Aus kann Probleme nach Updates und mit Treibern vermeiden, der Start dauert dann etwas länger. Microsoft empfiehlt, ihn eingeschaltet zu lassen.",
        kind: Kind::Toggle,
        store: Store::Reg(RegValue { hive: Hive::Machine, path: FASTSTART_PATH, name: "HiberbootEnabled", on: 1, off: 0, default_on: Some(true) }),
        admin: true,
        min_build: 0,
        battery_only: false,
        relogin: false,
        // „Require use of fast startup“ (WinInit.admx): aktiviert = Schnellstart erzwungen
        policies: &[Policy { hive: Hive::Machine, path: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "HiberbootEnabled", locks: &[1] }],
        ui_group: None,
    },
];

/// Was die Energie-Lesung zusätzlich weiss (einmal pro Lesung).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PowerInfo {
    pub power_mode: bool,
    pub active_scheme: Option<String>,
    /// vorhandene Pläne (GUID, Name)
    pub schemes: Vec<(String, String)>,
    pub hibernate: Option<bool>,
}

/// Hübscher Name für die bekannten Pläne, sonst der Name von Windows.
pub fn scheme_label(guid: &str, windows_name: &str) -> String {
    match guid {
        SCHEME_BALANCED => "Ausgewogen".into(),
        SCHEME_SAVER => "Energiesparmodus".into(),
        SCHEME_HIGH => "Höchstleistung".into(),
        _ if windows_name.trim().is_empty() => format!("Plan {}", &guid[..8.min(guid.len())]),
        _ => windows_name.trim().into(),
    }
}

/// Auswahl-Möglichkeiten einer Einstellung.
pub fn options(d: &Def, info: &PowerInfo) -> Vec<Opt> {
    match d.kind {
        Kind::Mode => MODES.iter().map(|(g, l)| Opt { value: PerfValue::Guid((*g).into()), label: (*l).into() }).collect(),
        Kind::Scheme => info.schemes.iter().map(|(g, n)| Opt { value: PerfValue::Guid(g.clone()), label: scheme_label(g, n) }).collect(),
        Kind::Minutes => TIMEOUTS.iter().map(|&t| Opt { value: PerfValue::Num(t), label: timeout_text(t) }).collect(),
        _ => Vec::new(),
    }
}

/// Ungewöhnlicher aktueller Wert (z. B. 4 Min) erscheint als eigene Option „(aktuell)“.
pub fn add_current_option(s: &mut SettingState) {
    let Some(v) = s.value.clone() else { return };
    if !matches!(s.kind, Kind::Minutes | Kind::Scheme | Kind::Mode | Kind::Choice) || s.options.iter().any(|o| o.value == v) {
        return;
    }
    let label = match &v {
        // Auswahl: bekannter, aber nicht angebotener Wert (z. B. Suche „Symbol und Beschriftung“)
        PerfValue::Num(n) if s.kind == Kind::Choice => match super::def(&s.id).map(|d| d.store) {
            Some(super::Store::RegChoice(c)) => format!("{} (aktuell)", c.label(*n).unwrap_or("unbekannt")),
            _ => return,
        },
        PerfValue::Num(n) => format!("{} (aktuell)", timeout_text(*n)),
        PerfValue::Guid(g) => format!("unbekannt ({})", &g[..8.min(g.len())]),
        _ => return,
    };
    s.options.push(Opt { value: v, label });
}

/// Sekunden → „5 Min“, „1 Std“, „nie“ (wie fmtUptime im Frontend).
pub fn timeout_text(secs: u32) -> String {
    match secs {
        0 => "nie".into(),
        s if s < 60 => format!("{s} s"),
        s if s % 3600 == 0 => format!("{} Std", s / 3600),
        s if s > 3600 => format!("{} Std {} Min", s / 3600, (s % 3600) / 60),
        s => format!("{} Min", s / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeitlimits_text() {
        assert_eq!(timeout_text(0), "nie");
        assert_eq!(timeout_text(60), "1 Min");
        assert_eq!(timeout_text(1800), "30 Min");
        assert_eq!(timeout_text(3600), "1 Std");
        assert_eq!(timeout_text(10800), "3 Std");
        assert_eq!(timeout_text(5400), "1 Std 30 Min");
        assert_eq!(timeout_text(240), "4 Min");
        assert_eq!(TIMEOUTS.len(), 12);
        assert!(TIMEOUTS.contains(&0), "„nie“ ist wählbar");
    }

    #[test]
    fn guids_wie_windows_sdk() {
        // Gleich wie GUID_* in winnt.h (windows-sys) – Schreibweise prüfen
        assert_eq!(super::super::guid_str(VIDEO_TIMEOUT), "3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e");
        assert_eq!(super::super::guid_str(STANDBY_TIMEOUT), "29f6c1db-86da-48c5-9fdb-f2b67b1f44da");
        for (g, _) in MODES {
            assert!(super::super::parse_guid(g).is_some());
        }
        for g in [SCHEME_BALANCED, SCHEME_SAVER, SCHEME_HIGH] {
            assert!(super::super::parse_guid(g).is_some());
        }
    }

    #[test]
    fn plan_namen() {
        assert_eq!(scheme_label(SCHEME_HIGH, "High performance"), "Höchstleistung");
        assert_eq!(scheme_label("11111111-2222-3333-4444-555555555555", " Lenovo Plan "), "Lenovo Plan");
        assert_eq!(scheme_label("11111111-2222-3333-4444-555555555555", ""), "Plan 11111111");
    }

    #[test]
    fn ungewoehnlicher_wert_wird_option() {
        let d = DEFS.iter().find(|d| d.id == "power.display.ac").unwrap();
        let caps = super::super::Caps { build: 26100, ..Default::default() };
        let mut s = super::super::build_state(d, super::super::Read::Value(PerfValue::Num(240)), &caps, None, options(d, &PowerInfo::default()));
        add_current_option(&mut s);
        assert_eq!(s.options.len(), 13);
        assert!(s.options.last().unwrap().label.contains("aktuell"));
        add_current_option(&mut s);
        assert_eq!(s.options.len(), 13, "nur einmal");
    }
}
