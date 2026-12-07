//! Karte „Windows-Extras“ – einfache Ein/Aus-Schalter, **nie Teil der Modi**.
//!
//! Aufgenommen wird nur, was belegt ist (Name, Wirkung, Windows-Version):
//! * Vorgeschlagene Inhalte in den Einstellungen: Microsoft setzt in den VDI-Empfehlungen
//!   („Optimizing Windows … for VDI“, learn.microsoft.com/windows-server/remote/remote-desktop-services/
//!   rds-vdi-recommendations-2004) `SubscribedContent-338393Enabled`, `-353694Enabled` und
//!   `-353696Enabled` auf 0, um „Show me suggested content in the Settings app“ abzuschalten.
//!   Ein Schalter in der Oberfläche, drei Registry-Werte (jeder einzeln gesichert).
//!   Richtlinie: „Turn off Windows Spotlight on Settings“ / „Turn off all Windows spotlight features“
//!   (Policy CSP Experience, HKCU\Software\Policies\Microsoft\Windows\CloudContent).
//! * Spielmodus: `HKCU\Software\Microsoft\GameBar\AutoGameModeEnabled` – Microsoft „Windows settings:
//!   Windows 11“ (nur für Windows 11 belegt, darum nur dort).
//!
//! Weggelassen, weil nicht belegbar (nur Foren): Tipps und Vorschläge (338389), Sperrbildschirm
//! (338387, RotatingLockScreenOverlayEnabled), Vorschläge im Startmenü (338388,
//! SystemPaneSuggestionsEnabled), globaler Schalter Hintergrund-Apps (GlobalUserDisabled).
//! Widgets (TaskbarDa): seit Februar 2024 sperrt Windows den Wert für fremde Programme (UCPD) –
//! weggelassen. „Fehlt = Standard an“ ist bei allen Werten hier ungeprüft (siehe PR).

use super::{Def, Group, Hive, Kind, Policy, RegValue, Store};

const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const CLOUD: &str = r"Software\Policies\Microsoft\Windows\CloudContent";

const SPOTLIGHT: &[Policy] = &[
    Policy { hive: Hive::User, path: CLOUD, name: "DisableWindowsSpotlightOnSettings", locks: &[1] },
    Policy { hive: Hive::User, path: CLOUD, name: "DisableWindowsSpotlightFeatures", locks: &[1] },
];

pub const SUGGESTED: &str = "extras.suggested";

const fn suggested(id: &'static str, name: &'static str) -> Def {
    Def {
        id,
        group: Group::Extras,
        label: "Vorgeschlagene Inhalte in den Einstellungen",
        help: "Windows blendet in der Einstellungen-App Vorschläge und Werbung für eigene Dienste ein.",
        kind: Kind::Toggle,
        store: Store::Reg(RegValue { hive: Hive::User, path: CDM, name, on: 1, off: 0, default_on: Some(true) }),
        admin: false,
        min_build: 0,
        battery_only: false,
        relogin: false,
        policies: SPOTLIGHT,
        ui_group: Some(SUGGESTED),
    }
}

pub const DEFS: &[Def] = &[
    suggested("extras.suggested.338393", "SubscribedContent-338393Enabled"),
    suggested("extras.suggested.353694", "SubscribedContent-353694Enabled"),
    suggested("extras.suggested.353696", "SubscribedContent-353696Enabled"),
    Def {
        id: "extras.gamemode",
        group: Group::Extras,
        label: "Spielmodus",
        help: "Windows bevorzugt laufende Spiele und hält Hintergrundarbeit zurück. Auf Arbeitsgeräten meist ohne Nutzen.",
        kind: Kind::Toggle,
        store: Store::Reg(RegValue { hive: Hive::User, path: r"Software\Microsoft\GameBar", name: "AutoGameModeEnabled", on: 1, off: 0, default_on: Some(true) }),
        admin: false,
        min_build: crate::winver::WIN11_BUILD,
        battery_only: false,
        relogin: false,
        policies: &[],
        ui_group: None,
    },
];
