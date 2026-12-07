//! Die drei Modi Sparsam · Ausgewogen · Leistung – reine Funktionen (getestet).
//!
//! Ein Modus ist eine **feste Liste von Zielwerten**, nicht mehr. Er betrifft nur Energiemodus
//! und Visuelle Effekte (inkl. Transparenz) – nie Autostart, Windows-Extras, Zeitlimits,
//! Schnellstart oder Ruhezustand.
//!
//! | Bereich              | Sparsam                | Ausgewogen       | Leistung                      |
//! |----------------------|------------------------|------------------|-------------------------------|
//! | Energiemodus Netz    | Beste Energieeffizienz | Ausgewogen       | Beste Leistung                |
//! | Energiemodus Akku    | Beste Energieeffizienz | Ausgewogen       | Beste Leistung (bewusst auch am Akku, Entscheid Lino) |
//! | Visuelle Effekte     | reduziert              | Windows-Standard | reduziert                     |
//! | Transparenz          | aus                    | an               | aus                           |
//!
//! Ohne Energiemodus (Windows 10): stattdessen der Energiesparplan (Energiesparmodus / Ausgewogen /
//! Höchstleistung) – aber nur, wenn es den Plan auf dem Gerät gibt (Sys-Conf legt keine an).
//! „Ausgewogen“ ist nicht „zurück zu meinem vorherigen Zustand“ – dafür gibt es Rückgängig.

use super::power::{MODE_BALANCED, MODE_EFFICIENCY, MODE_PERFORMANCE, SCHEME_BALANCED, SCHEME_HIGH, SCHEME_SAVER};
use super::visual::{table, REDUCED, STANDARD, TRANSPARENCY};
use super::{Caps, PerfValue, SettingState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeId {
    Saver,
    Balanced,
    Performance,
}

pub const MODES: [ModeId; 3] = [ModeId::Saver, ModeId::Balanced, ModeId::Performance];

pub const BATTERY_WARNING: &str = "Im Akkubetrieb verbraucht dieser Modus deutlich mehr Strom, der Akku ist schneller leer.";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: String,
    pub value: PerfValue,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeInfo {
    pub id: ModeId,
    pub label: String,
    /// Ein Satz, was der Modus tut
    pub summary: String,
    pub targets: Vec<Target>,
    /// Hinweise (Akku-Warnung, Plan statt Modus …)
    pub notes: Vec<String>,
}

pub fn label(m: ModeId) -> &'static str {
    match m {
        ModeId::Saver => "Sparsam",
        ModeId::Balanced => "Ausgewogen",
        ModeId::Performance => "Leistung",
    }
}

fn power_mode_guid(m: ModeId) -> &'static str {
    match m {
        ModeId::Saver => MODE_EFFICIENCY,
        ModeId::Balanced => MODE_BALANCED,
        ModeId::Performance => MODE_PERFORMANCE,
    }
}

fn fallback_scheme(m: ModeId) -> &'static str {
    match m {
        ModeId::Saver => SCHEME_SAVER,
        ModeId::Balanced => SCHEME_BALANCED,
        ModeId::Performance => SCHEME_HIGH,
    }
}

fn scheme_present(schemes: &[(String, String)], g: &str) -> bool {
    schemes.iter().any(|(s, _)| s == g)
}

/// Zielwerte eines Modus auf diesem Gerät.
pub fn targets(m: ModeId, caps: &Caps, schemes: &[(String, String)]) -> Vec<(String, PerfValue)> {
    let mut t = Vec::new();
    if caps.power_mode {
        let g = PerfValue::Guid(power_mode_guid(m).into());
        t.push(("power.mode.ac".to_string(), g.clone()));
        if caps.battery {
            t.push(("power.mode.dc".to_string(), g));
        }
    } else if scheme_present(schemes, fallback_scheme(m)) {
        t.push(("power.scheme".to_string(), PerfValue::Guid(fallback_scheme(m).into())));
    }
    match m {
        ModeId::Balanced => t.extend(table(STANDARD)),
        _ => t.extend(table(REDUCED)),
    }
    t.push((TRANSPARENCY.to_string(), PerfValue::Bool(m == ModeId::Balanced)));
    t
}

pub fn info(m: ModeId, caps: &Caps, schemes: &[(String, String)]) -> ModeInfo {
    let mut notes = Vec::new();
    let scheme_name = super::power::scheme_label(fallback_scheme(m), "");
    let power = if caps.power_mode {
        match m {
            ModeId::Saver => "Energiemodus „Beste Energieeffizienz“".to_string(),
            ModeId::Balanced => "Energiemodus „Ausgewogen“".to_string(),
            ModeId::Performance if caps.battery => "Energiemodus „Beste Leistung“ (auch im Akkubetrieb)".to_string(),
            ModeId::Performance => "Energiemodus „Beste Leistung“".to_string(),
        }
    } else if scheme_present(schemes, fallback_scheme(m)) {
        notes.push("Auf diesem System gibt es den Windows-Energiemodus nicht – stattdessen wird der Energiesparplan umgestellt.".to_string());
        format!("Energiesparplan „{scheme_name}“")
    } else {
        notes.push(format!("Den Energiesparplan „{scheme_name}“ gibt es auf diesem Gerät nicht (Sys-Conf legt keine Pläne an) – die Energie bleibt unverändert."));
        "Energie unverändert".to_string()
    };
    if caps.power_mode && !caps.balanced_active {
        notes.push("Der Energiemodus wirkt laut Microsoft nur mit dem Energiesparplan „Ausgewogen“ – gerade ist ein anderer Plan aktiv.".to_string());
    }
    if m == ModeId::Performance && caps.battery {
        notes.push(BATTERY_WARNING.to_string());
    }
    let summary = match m {
        ModeId::Saver => format!("Spart Strom: {power}; Animationen, Schatten und Transparenz aus."),
        ModeId::Balanced => format!("Windows-Standard: {power}; alle visuellen Effekte und Transparenz an."),
        ModeId::Performance => format!("Volle Leistung: {power}; Animationen, Schatten und Transparenz aus."),
    };
    let targets = targets(m, caps, schemes).into_iter().map(|(id, value)| Target { id, value }).collect();
    ModeInfo { id: m, label: label(m).into(), summary, targets, notes }
}

/// Welcher Modus entspricht dem Ist-Zustand? Nur wenn ALLE vergleichbaren Zielwerte eines Modus
/// passen (nicht lesbare/gesperrte/fehlende Einstellungen zählen nicht mit) und genau ein Modus
/// passt. Sonst None = „Benutzerdefiniert“.
pub fn detect(modes: &[(ModeId, Vec<(String, PerfValue)>)], states: &[SettingState]) -> Option<ModeId> {
    let matches: Vec<ModeId> = modes
        .iter()
        .filter(|(_, targets)| {
            let mut compared = 0;
            for (id, want) in targets {
                let Some(s) = states.iter().find(|s| &s.id == id) else { continue };
                if !s.comparable() {
                    continue;
                }
                compared += 1;
                if s.effective.as_ref() != Some(want) {
                    return false;
                }
            }
            compared > 0
        })
        .map(|(m, _)| *m)
        .collect();
    match matches.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf::{build_state, def, Read};

    fn schemes() -> Vec<(String, String)> {
        vec![(SCHEME_BALANCED.into(), "Balanced".into()), (SCHEME_HIGH.into(), "High".into())]
    }

    fn caps(power_mode: bool, battery: bool) -> Caps {
        Caps { power_mode, battery, build: if power_mode { 26100 } else { 19045 }, win11: power_mode, admin: true, balanced_active: true, hibernate: None }
    }

    /// Zustand, der genau den Zielwerten eines Modus entspricht.
    fn states_for(m: ModeId, c: &Caps) -> Vec<SettingState> {
        let mut out = Vec::new();
        for (id, v) in targets(m, c, &schemes()) {
            let d = def(&id).unwrap();
            let opts = crate::perf::power::options(d, &crate::perf::power::PowerInfo { schemes: schemes(), ..Default::default() });
            out.push(build_state(d, Read::Value(v), c, None, opts));
        }
        out
    }

    fn all(c: &Caps) -> Vec<(ModeId, Vec<(String, PerfValue)>)> {
        MODES.iter().map(|&m| (m, targets(m, c, &schemes()))).collect()
    }

    #[test]
    fn modus_tabellen_konsistent() {
        let c = caps(true, true);
        for m in MODES {
            let t = targets(m, &c, &schemes());
            // nur Energiemodus, Effekte, Transparenz – nie Autostart/Extras/Zeitlimits/Schnellstart
            for (id, _) in &t {
                assert!(id.starts_with("power.mode.") || id.starts_with("visual."), "{id}");
                assert!(def(id).is_some(), "{id} steht in der Whitelist");
            }
            let mut ids: Vec<_> = t.iter().map(|x| &x.0).collect();
            ids.dedup();
            assert_eq!(ids.len(), t.len(), "keine doppelten Ziele");
        }
        // Leistung = Beste Leistung auch im Akkubetrieb
        let perf = targets(ModeId::Performance, &c, &schemes());
        assert!(perf.contains(&("power.mode.dc".into(), PerfValue::Guid(MODE_PERFORMANCE.into()))));
        // Sparsam und Leistung teilen die reduzierten Effekte
        let fx = |m| targets(m, &c, &schemes()).into_iter().filter(|(id, _)| id.starts_with("visual.")).collect::<Vec<_>>();
        assert_eq!(fx(ModeId::Saver), fx(ModeId::Performance));
        assert_ne!(fx(ModeId::Saver), fx(ModeId::Balanced));
        assert!(targets(ModeId::Balanced, &c, &schemes()).contains(&(TRANSPARENCY.into(), PerfValue::Bool(true))));
        assert!(targets(ModeId::Saver, &c, &schemes()).contains(&(TRANSPARENCY.into(), PerfValue::Bool(false))));
    }

    #[test]
    fn desktop_ohne_akku_keine_akku_zeilen() {
        for m in MODES {
            let t = targets(m, &caps(true, false), &schemes());
            assert!(t.iter().all(|(id, _)| id != "power.mode.dc"), "{m:?}");
        }
        assert!(!info(ModeId::Performance, &caps(true, false), &schemes()).notes.iter().any(|n| n == BATTERY_WARNING));
        assert!(info(ModeId::Performance, &caps(true, true), &schemes()).notes.iter().any(|n| n == BATTERY_WARNING), "Warnung nur mit Akku");
        assert!(!info(ModeId::Saver, &caps(true, true), &schemes()).notes.iter().any(|n| n == BATTERY_WARNING));
    }

    #[test]
    fn windows10_rueckfall_auf_plaene() {
        let c = caps(false, true);
        assert!(targets(ModeId::Performance, &c, &schemes()).contains(&("power.scheme".into(), PerfValue::Guid(SCHEME_HIGH.into()))));
        // Energiesparmodus-Plan fehlt → Energie bleibt unverändert, ehrlicher Hinweis
        let saver = targets(ModeId::Saver, &c, &schemes());
        assert!(saver.iter().all(|(id, _)| !id.starts_with("power.")));
        assert!(info(ModeId::Saver, &c, &schemes()).notes.iter().any(|n| n.contains("gibt es auf diesem Gerät nicht")));
        assert!(info(ModeId::Balanced, &c, &schemes()).notes.iter().any(|n| n.contains("Energiesparplan umgestellt")));
    }

    #[test]
    fn erkennung_exakt() {
        let c = caps(true, true);
        for m in MODES {
            assert_eq!(detect(&all(&c), &states_for(m, &c)), Some(m), "{m:?}");
        }
    }

    #[test]
    fn erkennung_teilweise_ist_benutzerdefiniert() {
        let c = caps(true, true);
        let mut s = states_for(ModeId::Performance, &c);
        let i = s.iter().position(|x| x.id == "visual.dropshadow").unwrap();
        s[i].value = Some(PerfValue::Bool(true));
        s[i].effective = Some(PerfValue::Bool(true));
        assert_eq!(detect(&all(&c), &s), None);
    }

    #[test]
    fn unlesbares_zaehlt_nicht() {
        let c = caps(true, true);
        let mut s = states_for(ModeId::Saver, &c);
        // Effekt durch Richtlinie gesperrt und „falsch“ → zählt nicht, Modus gilt weiterhin
        let i = s.iter().position(|x| x.id == "visual.dropshadow").unwrap();
        s[i].effective = Some(PerfValue::Bool(true));
        s[i].avail = crate::perf::Avail::Policy;
        assert_eq!(detect(&all(&c), &s), Some(ModeId::Saver));
        // Energie nicht lesbar → Sparsam und Leistung sehen gleich aus → Benutzerdefiniert
        for x in s.iter_mut().filter(|x| x.id.starts_with("power.")) {
            x.avail = crate::perf::Avail::Unreadable;
            x.effective = None;
        }
        assert_eq!(detect(&all(&c), &s), None, "nicht eindeutig");
        // gar nichts vergleichbar → nie ein Modus
        assert_eq!(detect(&all(&c), &[]), None);
    }

    #[test]
    fn transparenz_fehlt_gilt_als_standard_an() {
        let c = caps(true, false);
        let mut s = states_for(ModeId::Balanced, &c);
        let i = s.iter().position(|x| x.id == TRANSPARENCY).unwrap();
        s[i] = build_state(def(TRANSPARENCY).unwrap(), Read::Value(PerfValue::Unset), &c, None, vec![]);
        assert_eq!(detect(&all(&c), &s), Some(ModeId::Balanced));
    }
}
