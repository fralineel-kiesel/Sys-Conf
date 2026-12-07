//! Bereich „Einstellungen“ des Moduls Einrichten – **Erweiterung der Whitelist aus Etappe 4**.
//!
//! Diese Einträge hängen hinten an `perf::defs()` an. Damit gelten für sie automatisch dieselben
//! Regeln: Plan → Sheet → Snapshot → Schreiben mit Zurücklesen → Rückgängig. Es gibt keinen
//! zweiten Schreibweg. Regeln für diese Datei:
//! * **Nur HKCU**, nie Adminrechte, nie `Policies` (Richtlinien werden nur gelesen, um zu sperren).
//! * **Nur Belegstufe A oder B** (Quellen und Stufe je Eintrag: `docs/einrichten-quellen.md`).
//! * Kein Neustart des Explorers, keine Abmeldung, keine Änderungsmeldung (für diese Werte ist
//!   keine dokumentiert) – das Sheet sagt ehrlich, wann etwas wirkt (`effect_note`).
//!
//! Weggelassen (nicht belegbar oder geschützt): Standortzugriff (ConsentStore, nur eine Quelle),
//! Copilot-Knopf (nur eine Quelle), Widgets `TaskbarDa` (von Windows gegen fremde Programme
//! geschützt), „Empfohlen“ ganz ausblenden (nur als Richtlinie).

use crate::perf::{Def, Group, Hive, Kind, Policy, RegChoice, RegValue, Store};

const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const W11: u32 = crate::winver::WIN11_BUILD;

/// Kleiner Baukasten für einen Ein/Aus-Schalter unter HKCU.
#[allow(clippy::too_many_arguments)]
const fn toggle(
    id: &'static str,
    group: Group,
    label: &'static str,
    help: &'static str,
    path: &'static str,
    name: &'static str,
    on: u32,
    off: u32,
    default_on: Option<bool>,
    min_build: u32,
    policies: &'static [Policy],
) -> Def {
    Def {
        id,
        group,
        label,
        help,
        kind: Kind::Toggle,
        store: Store::Reg(RegValue { hive: Hive::User, path, name, on, off, default_on }),
        admin: false,
        min_build,
        battery_only: false,
        relogin: false,
        policies,
        ui_group: None,
    }
}

// --- Richtlinien (nur lesen; Orte laut Policy CSP „ADMX mapping“) -----------------------------
const ADVERTISING_POLICY: &[Policy] = &[Policy { hive: Hive::Machine, path: r"Software\Policies\Microsoft\Windows\AdvertisingInfo", name: "DisabledByGroupPolicy", locks: &[1] }];
const TAILORED_POLICY: &[Policy] = &[Policy { hive: Hive::User, path: r"Software\Policies\Microsoft\Windows\CloudContent", name: "DisableTailoredExperiencesWithDiagnosticData", locks: &[1] }];
const INKING_POLICY: &[Policy] = &[Policy { hive: Hive::Machine, path: r"Software\Microsoft\Windows\CurrentVersion\Policies\TextInput", name: "AllowLinguisticDataCollection", locks: &[0] }];
const SEARCH_POLICY: &[Policy] = &[
    Policy { hive: Hive::Machine, path: r"Software\Policies\Microsoft\Windows\Windows Search", name: "SearchOnTaskbarMode", locks: &[0, 1, 2, 3] },
    Policy { hive: Hive::Machine, path: r"Software\Policies\Microsoft\Windows\Windows Search", name: "DisableSearch", locks: &[1] },
];
const TASKVIEW_POLICY: &[Policy] = &[
    Policy { hive: Hive::User, path: r"Software\Policies\Microsoft\Windows\Explorer", name: "HideTaskViewButton", locks: &[1] },
    Policy { hive: Hive::Machine, path: r"Software\Policies\Microsoft\Windows\Explorer", name: "HideTaskViewButton", locks: &[1] },
];

/// Werte der Taskleisten-Suche (SOPH `TaskbarSearch`, W11D, WU). 3 = „Symbol und Beschriftung“
/// gibt es nur auf neueren Builds – darum nur bekannt (Anzeige/Wiederherstellen), nicht angeboten.
const SEARCH_OFFERED: &[(u32, &str)] = &[(0, "ausgeblendet"), (1, "nur Symbol"), (2, "Suchfeld")];
const SEARCH_KNOWN: &[(u32, &str)] = &[(3, "Symbol und Beschriftung")];

pub const DEFS: &[Def] = &[
    // --- Datenschutz (Gegenstück zu den Fragen im Windows-Setup, nur pro Benutzer) -------------
    toggle(
        "privacy.advertising_id",
        Group::Privacy,
        "Werbe-ID für personalisierte Werbung",
        "Apps dürfen eine Werbe-ID nutzen, um dir passende Werbung zu zeigen.",
        r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
        "Enabled",
        1,
        0,
        None,
        0,
        ADVERTISING_POLICY,
    ),
    toggle(
        "privacy.tailored",
        Group::Privacy,
        "Individuelle Erlebnisse mit Diagnosedaten",
        "Microsoft nutzt deine Diagnosedaten für persönliche Tipps, Werbung und Empfehlungen.",
        r"Software\Microsoft\Windows\CurrentVersion\Privacy",
        "TailoredExperiencesWithDiagnosticDataEnabled",
        1,
        0,
        None,
        0,
        TAILORED_POLICY,
    ),
    toggle(
        "privacy.inking",
        Group::Privacy,
        "Freihand- und Eingabeerkennung verbessern",
        "Windows schickt Freihand- und Tippdaten an Microsoft, um die Erkennung zu verbessern.",
        r"Software\Microsoft\Input\TIPC",
        "Enabled",
        1,
        0,
        None,
        0,
        INKING_POLICY,
    ),
    toggle(
        "privacy.language_list",
        Group::Privacy,
        "Websites dürfen meine Sprachliste abrufen",
        "Websites erfahren, welche Sprachen du eingestellt hast, um Inhalte passend anzuzeigen.",
        r"Control Panel\International\User Profile",
        "HttpAcceptLanguageOptOut",
        0,
        1,
        Some(true),
        0,
        &[],
    ),
    toggle(
        "privacy.track_progs",
        Group::Privacy,
        "App-Starts für Start und Suche merken",
        "Windows merkt sich, welche Apps du startest, und passt Startmenü und Suche daran an.",
        ADVANCED,
        "Start_TrackProgs",
        1,
        0,
        None,
        0,
        &[],
    ),
    // --- Explorer, Taskleiste, Startmenü -------------------------------------------------------
    toggle(
        "explorer.file_ext",
        Group::Shell,
        "Dateiendungen anzeigen",
        "Der Explorer zeigt Endungen wie .pdf oder .exe – so erkennt man getarnte Dateien.",
        ADVANCED,
        "HideFileExt",
        0,
        1,
        Some(false),
        0,
        &[],
    ),
    toggle(
        "explorer.hidden",
        Group::Shell,
        "Versteckte Dateien und Ordner anzeigen",
        "Geschützte Systemdateien bleiben trotzdem ausgeblendet (die fasst Sys-Conf nie an).",
        ADVANCED,
        "Hidden",
        1,
        2,
        Some(false),
        0,
        &[],
    ),
    toggle(
        "explorer.launch_this_pc",
        Group::Shell,
        "Explorer öffnet „Dieser PC“",
        "Ein neues Explorer-Fenster zeigt die Laufwerke statt „Start“ bzw. „Schnellzugriff“.",
        ADVANCED,
        "LaunchTo",
        1,
        2,
        Some(false),
        0,
        &[],
    ),
    toggle(
        "taskbar.align_left",
        Group::Shell,
        "Taskleiste links ausrichten",
        "Startknopf und Apps stehen links statt in der Mitte – wie bei Windows 10.",
        ADVANCED,
        "TaskbarAl",
        0,
        1,
        Some(false),
        W11,
        &[],
    ),
    Def {
        id: "taskbar.search",
        group: Group::Shell,
        label: "Suche in der Taskleiste",
        help: "Wie die Suche in der Taskleiste erscheint.",
        kind: Kind::Choice,
        store: Store::RegChoice(RegChoice { hive: Hive::User, path: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "SearchboxTaskbarMode", offered: SEARCH_OFFERED, known: SEARCH_KNOWN }),
        admin: false,
        min_build: W11,
        battery_only: false,
        relogin: false,
        policies: SEARCH_POLICY,
        ui_group: None,
    },
    toggle(
        "taskbar.taskview",
        Group::Shell,
        "Knopf „Aufgabenansicht“ in der Taskleiste",
        "Zeigt den Knopf für die Übersicht aller Fenster und Desktops.",
        ADVANCED,
        "ShowTaskViewButton",
        1,
        0,
        None,
        W11,
        TASKVIEW_POLICY,
    ),
    toggle(
        "start.recommendations",
        Group::Shell,
        "Empfehlungen im Startmenü (Tipps, neue Apps)",
        "Windows zeigt im Startmenü Tipps, Verknüpfungen und neue Apps. Wirkung je nach Build verschieden.",
        ADVANCED,
        "Start_IrisRecommendations",
        1,
        0,
        None,
        W11,
        &[],
    ),
];

/// Wann wirkt die Änderung? (Hinweis im Sheet und im Ergebnis.) Sys-Conf startet den Explorer
/// nie neu und meldet nie ab.
pub const NOTE_EXPLORER: &str = "wirkt im nächsten Explorer-Fenster (sonst nach erneuter Anmeldung)";
pub const NOTE_TASKBAR: &str = "wirkt eventuell erst nach erneuter Anmeldung";

pub fn effect_note(id: &str) -> Option<&'static str> {
    match id {
        "explorer.file_ext" | "explorer.hidden" | "explorer.launch_this_pc" => Some(NOTE_EXPLORER),
        "taskbar.align_left" | "taskbar.search" | "taskbar.taskview" | "start.recommendations" | "privacy.track_progs" => Some(NOTE_TASKBAR),
        _ => None,
    }
}

/// Darf diese Einstellung im Modul Einrichten (Plan, Preset) vorkommen?
/// Eigene Einträge plus die Windows-Extras aus Etappe 4 – nie Energie, Effekte oder Autostart
/// (die sind geräteabhängig und gehören zum Modul Leistung).
pub fn allowed_in_setup(id: &str) -> bool {
    matches!(crate::perf::def(id).map(|d| d.group), Some(Group::Privacy | Group::Shell | Group::Extras))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf::{build_state, def, Avail, Caps, PerfValue, Read};

    #[test]
    fn nur_hkcu_ohne_admin_und_ohne_policies() {
        for d in DEFS {
            assert!(!d.admin, "{}: nie Adminrechte", d.id);
            assert!(matches!(d.group, Group::Privacy | Group::Shell), "{}", d.id);
            match d.store {
                Store::Reg(r) => {
                    assert_eq!(r.hive, Hive::User, "{}", d.id);
                    assert!(!r.path.to_ascii_lowercase().contains("policies"), "{}", d.id);
                    assert_ne!(r.on, r.off, "{}", d.id);
                }
                Store::RegChoice(c) => {
                    assert_eq!(c.hive, Hive::User, "{}", d.id);
                    assert!(!c.offered.is_empty());
                    for (v, _) in c.known {
                        assert!(!c.offered.iter().any(|(o, _)| o == v), "{}: bekannt ≠ angeboten", d.id);
                    }
                }
                _ => panic!("{}: nur Registry-Werte unter HKCU", d.id),
            }
            for p in d.policies {
                assert!(p.path.to_ascii_lowercase().contains("policies"), "{}: Richtlinien nur lesen", d.id);
            }
        }
    }

    #[test]
    fn nie_showsuperhidden_und_nie_widgets() {
        for d in DEFS {
            if let Store::Reg(r) = d.store {
                assert_ne!(r.name, "ShowSuperHidden");
                assert_ne!(r.name, "TaskbarDa", "von Windows geschützt – weggelassen");
                assert_ne!(r.name, "ShowCopilotButton", "nur eine Quelle – weggelassen");
            }
        }
    }

    #[test]
    fn erlaubt_im_modul() {
        assert!(allowed_in_setup("privacy.advertising_id"));
        assert!(allowed_in_setup("extras.gamemode"), "Windows-Extras aus Etappe 4 dürfen in Presets");
        assert!(!allowed_in_setup("power.scheme"), "Energie gehört zu Leistung");
        assert!(!allowed_in_setup("visual.dropshadow"));
        assert!(!allowed_in_setup("startup:hkcu:x"));
        assert!(!allowed_in_setup("gibts.nicht"));
    }

    #[test]
    fn auswahl_suche() {
        let d = def("taskbar.search").unwrap();
        let caps = Caps { build: 26100, win11: true, ..Caps::default() };
        let opts = match d.store {
            Store::RegChoice(c) => c.offered.iter().map(|&(v, l)| crate::perf::Opt { value: PerfValue::Num(v), label: l.into() }).collect(),
            _ => vec![],
        };
        let mut s = build_state(d, Read::Value(PerfValue::Num(3)), &caps, None, opts);
        crate::perf::power::add_current_option(&mut s);
        assert_eq!(s.avail, Avail::Ok);
        assert!(s.options.iter().any(|o| o.label.contains("Symbol und Beschriftung")), "bekannter Wert erscheint als „aktuell“");
        assert_eq!(crate::perf::value_text(&s, &PerfValue::Num(2)), "Suchfeld");
        // Windows 10: nur Windows 11
        let s = build_state(d, Read::Value(PerfValue::Num(1)), &Caps { build: 19045, ..caps }, None, vec![]);
        assert_eq!(s.avail, Avail::Missing);
    }

    #[test]
    fn wirkung() {
        assert_eq!(effect_note("explorer.file_ext"), Some(NOTE_EXPLORER));
        assert_eq!(effect_note("privacy.advertising_id"), None);
    }
}
