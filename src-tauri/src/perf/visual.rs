//! Karte „Visuelle Effekte“ – das Gegenstück zu `sysdm.cpl` → Leistungsoptionen → Visuelle Effekte.
//!
//! **Wichtig (belegt):** Der Registrywert `VisualFXSetting` ist nach Raymond Chen nur „zur Anzeige“
//! (devblogs.microsoft.com/oldnewthing/20140123-00): Er merkt sich nur, welcher Radio-Button im Dialog
//! gewählt war. Ihn umzuschreiben bewirkt nichts. Darum ändert Sys-Conf jeden Effekt mit dem
//! passenden `SystemParametersInfoW`-Aufruf (Microsoft-Doku „SystemParametersInfoW“) und schreibt
//! `VisualFXSetting` NICHT (siehe PR: bewusst weggelassen – nicht belegbar, dass es nötig ist).
//! `UserPreferencesMask` wird nie von Hand bearbeitet.
//!
//! Schreiben: `SPIF_UPDATEINIFILE` (dauerhaft im Benutzerprofil), danach selbst
//! `WM_SETTINGCHANGE` mit `SendMessageTimeoutW(…, SMTO_ABORTIFHUNG, …)` – nicht `SPIF_SENDCHANGE`,
//! weil das blockiert, wenn irgendein Fenster hängt (Raymond Chen, oldnewthing 20050310-00).
//! Lesen immer über SPI (liefert den wirklichen Zustand, auch vorübergehende Werte).
//!
//! Weggelassen, weil nur aus Foren belegt: Animationen in der Taskleiste (TaskbarAnimations),
//! Peek (EnableAeroPeek), Taskleisten-Miniaturansichten speichern (AlwaysHibernateThumbnails),
//! durchscheinendes Auswahlrechteck (ListviewAlphaSelect), Schlagschatten für Symbolbeschriftungen
//! (ListviewShadow), Miniaturansichten statt Symbole (IconsOnly).
//!
//! Alles hier gilt nur für den aktuellen Benutzer.

use super::{Def, Group, Hive, Kind, PerfValue, Policy, RegValue, Store};

/// Wie der SPI-Aufruf seinen Wert bekommt (laut Microsoft-Doku je Konstante verschieden!).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpiStyle {
    /// GET: pvParam zeigt auf BOOL. SET: Wert in pvParam (als Zeiger umgewandelt).
    PvBool,
    /// SET: Wert in uiParam (SPI_SETDRAGFULLWINDOWS)
    UiBool,
    /// ANIMATIONINFO-Struktur, uiParam = cbSize (SPI_GET/SETANIMATION, iMinAnimate)
    Animation,
    /// nur lesen (pvParam zeigt auf BOOL)
    ReadOnly,
}

#[derive(Debug, Clone, Copy)]
pub struct Spi {
    pub get: u32,
    pub set: u32,
    pub style: SpiStyle,
}

// SPI-Konstanten (Werte aus winuser.h / Microsoft-Doku; unter Windows prüft `const _` unten gegen windows-sys)
pub const SPI_GETUIEFFECTS: u32 = 0x103E;
pub const SPI_SETUIEFFECTS: u32 = 0x103F;
pub const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
pub const SPI_SETCLIENTAREAANIMATION: u32 = 0x1043;
pub const SPI_GETANIMATION: u32 = 0x0048;
pub const SPI_SETANIMATION: u32 = 0x0049;
pub const SPI_GETMENUANIMATION: u32 = 0x1002;
pub const SPI_SETMENUANIMATION: u32 = 0x1003;
pub const SPI_GETSELECTIONFADE: u32 = 0x1014;
pub const SPI_SETSELECTIONFADE: u32 = 0x1015;
pub const SPI_GETTOOLTIPANIMATION: u32 = 0x1016;
pub const SPI_SETTOOLTIPANIMATION: u32 = 0x1017;
pub const SPI_GETCOMBOBOXANIMATION: u32 = 0x1004;
pub const SPI_SETCOMBOBOXANIMATION: u32 = 0x1005;
pub const SPI_GETLISTBOXSMOOTHSCROLLING: u32 = 0x1006;
pub const SPI_SETLISTBOXSMOOTHSCROLLING: u32 = 0x1007;
pub const SPI_GETDROPSHADOW: u32 = 0x1024;
pub const SPI_SETDROPSHADOW: u32 = 0x1025;
pub const SPI_GETCURSORSHADOW: u32 = 0x101A;
pub const SPI_SETCURSORSHADOW: u32 = 0x101B;
pub const SPI_GETDRAGFULLWINDOWS: u32 = 0x0026;
pub const SPI_SETDRAGFULLWINDOWS: u32 = 0x0025;
pub const SPI_GETFONTSMOOTHING: u32 = 0x004A;

#[cfg(windows)]
const _: () = {
    use windows_sys::Win32::UI::WindowsAndMessaging as W;
    assert!(SPI_GETUIEFFECTS == W::SPI_GETUIEFFECTS && SPI_SETUIEFFECTS == W::SPI_SETUIEFFECTS);
    assert!(SPI_GETCLIENTAREAANIMATION == W::SPI_GETCLIENTAREAANIMATION && SPI_SETCLIENTAREAANIMATION == W::SPI_SETCLIENTAREAANIMATION);
    assert!(SPI_GETANIMATION == W::SPI_GETANIMATION && SPI_SETANIMATION == W::SPI_SETANIMATION);
    assert!(SPI_GETMENUANIMATION == W::SPI_GETMENUANIMATION && SPI_SETMENUANIMATION == W::SPI_SETMENUANIMATION);
    assert!(SPI_GETSELECTIONFADE == W::SPI_GETSELECTIONFADE && SPI_SETSELECTIONFADE == W::SPI_SETSELECTIONFADE);
    assert!(SPI_GETTOOLTIPANIMATION == W::SPI_GETTOOLTIPANIMATION && SPI_SETTOOLTIPANIMATION == W::SPI_SETTOOLTIPANIMATION);
    assert!(SPI_GETCOMBOBOXANIMATION == W::SPI_GETCOMBOBOXANIMATION && SPI_SETCOMBOBOXANIMATION == W::SPI_SETCOMBOBOXANIMATION);
    assert!(SPI_GETLISTBOXSMOOTHSCROLLING == W::SPI_GETLISTBOXSMOOTHSCROLLING && SPI_SETLISTBOXSMOOTHSCROLLING == W::SPI_SETLISTBOXSMOOTHSCROLLING);
    assert!(SPI_GETDROPSHADOW == W::SPI_GETDROPSHADOW && SPI_SETDROPSHADOW == W::SPI_SETDROPSHADOW);
    assert!(SPI_GETCURSORSHADOW == W::SPI_GETCURSORSHADOW && SPI_SETCURSORSHADOW == W::SPI_SETCURSORSHADOW);
    assert!(SPI_GETDRAGFULLWINDOWS == W::SPI_GETDRAGFULLWINDOWS && SPI_SETDRAGFULLWINDOWS == W::SPI_SETDRAGFULLWINDOWS);
    assert!(SPI_GETFONTSMOOTHING == W::SPI_GETFONTSMOOTHING);
};

const NONE: &[Policy] = &[];

const fn fx(id: &'static str, label: &'static str, help: &'static str, get: u32, set: u32, style: SpiStyle) -> Def {
    Def {
        id,
        group: Group::Visual,
        label,
        help,
        kind: if matches!(style, SpiStyle::ReadOnly) { Kind::Info } else { Kind::Toggle },
        store: Store::Spi(Spi { get, set, style }),
        admin: false,
        min_build: 0,
        battery_only: false,
        relogin: false,
        policies: NONE,
        ui_group: None,
    }
}

pub const TRANSPARENCY: &str = "visual.transparency";

pub const DEFS: &[Def] = &[
    fx(
        "visual.uieffects",
        "Oberflächen-Effekte allgemein",
        "Hauptschalter von Windows: Ist er aus, bleiben Menü-, Quickinfo-, Listen- und Mauszeiger-Effekte aus, egal wie sie einzeln stehen.",
        SPI_GETUIEFFECTS,
        SPI_SETUIEFFECTS,
        SpiStyle::PvBool,
    ),
    fx("visual.clientanim", "Animationen in Fenstern und Steuerelementen", "Z. B. weiche Übergänge in Fenstern und Schaltflächen.", SPI_GETCLIENTAREAANIMATION, SPI_SETCLIENTAREAANIMATION, SpiStyle::PvBool),
    fx("visual.minmax", "Fenster beim Minimieren und Maximieren animieren", "Fenster „fliegen“ in die Taskleiste und zurück.", SPI_GETANIMATION, SPI_SETANIMATION, SpiStyle::Animation),
    fx("visual.menuanim", "Menüs ein- oder ausblenden", "Menüs gleiten oder blenden ein, statt sofort zu erscheinen.", SPI_GETMENUANIMATION, SPI_SETMENUANIMATION, SpiStyle::PvBool),
    fx("visual.selectionfade", "Menüeinträge nach dem Klicken ausblenden", "Der gewählte Menüeintrag verblasst langsam.", SPI_GETSELECTIONFADE, SPI_SETSELECTIONFADE, SpiStyle::PvBool),
    fx("visual.tooltipanim", "Quickinfos ein- oder ausblenden", "Kleine Hinweise beim Zeigen mit der Maus blenden ein.", SPI_GETTOOLTIPANIMATION, SPI_SETTOOLTIPANIMATION, SpiStyle::PvBool),
    fx("visual.combo", "Dropdown-Listen aufklappen", "Auswahllisten klappen animiert auf.", SPI_GETCOMBOBOXANIMATION, SPI_SETCOMBOBOXANIMATION, SpiStyle::PvBool),
    fx("visual.listscroll", "Sanftes Scrollen in Listen", "Listen scrollen weich statt zeilenweise.", SPI_GETLISTBOXSMOOTHSCROLLING, SPI_SETLISTBOXSMOOTHSCROLLING, SpiStyle::PvBool),
    fx("visual.dropshadow", "Schatten unter Fenstern", "Fenster werfen einen Schatten.", SPI_GETDROPSHADOW, SPI_SETDROPSHADOW, SpiStyle::PvBool),
    fx("visual.cursorshadow", "Schatten unter dem Mauszeiger", "Der Mauszeiger wirft einen Schatten.", SPI_GETCURSORSHADOW, SPI_SETCURSORSHADOW, SpiStyle::PvBool),
    fx("visual.dragfull", "Fensterinhalt beim Ziehen anzeigen", "Beim Verschieben wird das ganze Fenster gezeichnet statt nur ein Rahmen.", SPI_GETDRAGFULLWINDOWS, SPI_SETDRAGFULLWINDOWS, SpiStyle::UiBool),
    fx(
        "visual.fontsmoothing",
        "Bildschirmschriftarten glätten",
        "Für die Lesbarkeit wichtig – Sys-Conf zeigt den Zustand nur an und ändert ihn nie.",
        SPI_GETFONTSMOOTHING,
        0,
        SpiStyle::ReadOnly,
    ),
    Def {
        id: TRANSPARENCY,
        group: Group::Visual,
        label: "Transparenzeffekte",
        help: "Durchscheinende Taskleiste, Startmenü und Fensterflächen (Einstellungen → Personalisierung → Farben). Folgt die Taskleiste nicht sofort: nach erneuter Anmeldung.",
        kind: Kind::Toggle,
        // Microsoft „Windows settings: common“ (EnableTransparency, 0/1)
        store: Store::Reg(RegValue {
            hive: Hive::User,
            path: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            name: "EnableTransparency",
            on: 1,
            off: 0,
            default_on: Some(true),
        }),
        admin: false,
        min_build: 0,
        battery_only: false,
        relogin: false,
        policies: NONE,
        ui_group: None,
    },
];

/// „Reduziert“ (Modi Sparsam und Leistung): alle Animationen, Schatten und Ein-/Ausblenden aus.
/// Der Hauptschalter und „Fensterinhalt beim Ziehen“ bleiben, wie sie sind (keine Animation/kein Schatten).
pub const REDUCED: &[(&str, bool)] = &[
    ("visual.clientanim", false),
    ("visual.minmax", false),
    ("visual.menuanim", false),
    ("visual.selectionfade", false),
    ("visual.tooltipanim", false),
    ("visual.combo", false),
    ("visual.listscroll", false),
    ("visual.dropshadow", false),
    ("visual.cursorshadow", false),
];

/// „Windows-Standard“ (Modus Ausgewogen): wie eine frische Installation mit „Optimale Darstellung
/// automatisch auswählen“ auf normaler Hardware – alle Effekte dieser Liste an (ungeprüft: Microsoft
/// nennt keine Liste; Quellen aus der Praxis sagen „alles an ausser Miniaturansichten speichern“,
/// das Sys-Conf ohnehin nicht verwaltet). Lino vergleicht mit einer frischen VM.
pub const STANDARD: &[(&str, bool)] = &[
    ("visual.uieffects", true),
    ("visual.clientanim", true),
    ("visual.minmax", true),
    ("visual.menuanim", true),
    ("visual.selectionfade", true),
    ("visual.tooltipanim", true),
    ("visual.combo", true),
    ("visual.listscroll", true),
    ("visual.dropshadow", true),
    ("visual.cursorshadow", true),
    ("visual.dragfull", true),
];

/// Tabelle als Zielwerte.
pub fn table(t: &[(&'static str, bool)]) -> Vec<(String, PerfValue)> {
    t.iter().map(|(id, v)| ((*id).to_string(), PerfValue::Bool(*v))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabellen_passen_zur_whitelist() {
        for (id, _) in REDUCED.iter().chain(STANDARD) {
            let d = DEFS.iter().find(|d| d.id == *id).unwrap_or_else(|| panic!("{id} fehlt in DEFS"));
            assert_eq!(d.kind, Kind::Toggle, "{id}: nur änderbare Effekte");
        }
        // jeder reduzierte Effekt hat einen Standardwert (sonst wäre Ausgewogen ≠ Gegenteil)
        for (id, v) in REDUCED {
            assert!(!v);
            assert_eq!(STANDARD.iter().find(|(s, _)| s == id).map(|x| x.1), Some(true), "{id}");
        }
    }

    #[test]
    fn schriftglaettung_nie_in_tabellen() {
        for (id, _) in REDUCED.iter().chain(STANDARD) {
            assert_ne!(*id, "visual.fontsmoothing", "ClearType bleibt immer unverändert");
            assert_ne!(*id, TRANSPARENCY, "Transparenz ist eine eigene Zeile der Modus-Tabelle");
        }
    }

    #[test]
    fn spi_stil_wie_doku() {
        let style = |id: &str| match DEFS.iter().find(|d| d.id == id).unwrap().store {
            Store::Spi(s) => s.style,
            _ => panic!(),
        };
        // laut Microsoft: DRAGFULLWINDOWS setzt über uiParam, ANIMATION über ANIMATIONINFO
        assert_eq!(style("visual.dragfull"), SpiStyle::UiBool);
        assert_eq!(style("visual.minmax"), SpiStyle::Animation);
        assert_eq!(style("visual.dropshadow"), SpiStyle::PvBool);
        assert_eq!(style("visual.fontsmoothing"), SpiStyle::ReadOnly);
    }
}
