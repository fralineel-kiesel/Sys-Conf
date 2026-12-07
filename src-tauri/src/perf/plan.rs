//! Planen: Ist-Zustand + Wunsch → Liste von Schritten (rein, getestet).
//!
//! Das Sheet „Das wird geändert“ zeigt **genau diese Liste**, und `exec.rs` führt danach genau
//! diese Liste aus (gespeichert unter einer Plan-ID; das Frontend schickt beim Anwenden nur die ID).
//!
//! Prüfung (Whitelist): unbekannte IDs und unerlaubte Werte werden abgewiesen – der ganze Plan,
//! nicht nur der eine Schritt. Richtlinie, fehlende Adminrechte, fehlende Funktion → Schritt wird
//! übersprungen und erklärt (kein Fehler).

use super::modes::{self, ModeId};
use super::power::{MODES, TIMEOUTS, TIMEOUT_RESTORE_MAX};
use super::startup::{self, Approved};
use super::{value_text, Avail, Group, Kind, PerfValue, SettingState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub id: String,
    pub value: PerfValue,
}

/// Was das Frontend schickt: Änderungen (IDs + Werte) ODER die ID eines Snapshots.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanRequest {
    #[serde(default)]
    pub changes: Vec<Change>,
    /// Kam der Wunsch von einem Modus? (nur für die Beschriftung im Verlauf)
    #[serde(default)]
    pub mode: Option<ModeId>,
    /// Snapshot wiederherstellen (ID aus dem Verlauf)
    #[serde(default)]
    pub restore: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// wird geschrieben
    Change,
    /// ist schon so
    Same,
    /// wird nicht angefasst (Grund in `reason`)
    Skip,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub label: String,
    pub group: Group,
    /// Rohwert vorher (None = nicht lesbar / gibt es nicht)
    pub from: Option<PerfValue>,
    /// Rohwert nachher (bei Autostart schon die fertigen Bytes)
    pub to: PerfValue,
    pub from_text: String,
    pub to_text: String,
    pub action: Action,
    pub reason: String,
    /// „wirkt nach erneuter Anmeldung“, „braucht Adminrechte“ …
    pub notes: Vec<String>,
    pub admin: bool,
    pub ui_group: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: u64,
    pub label: String,
    pub restore: bool,
    pub steps: Vec<Step>,
    /// Hinweise oben im Sheet (Akku-Warnung, Plan statt Modus …)
    pub notes: Vec<String>,
    /// Anzahl Schritte mit Action::Change
    pub changes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// vom Frontend (Modus oder Einzelschalter) – streng
    User,
    /// aus einem eigenen Snapshot – Ungültiges wird übersprungen statt abgewiesen
    Restore,
}

pub const RELOGIN_NOTE: &str = "wirkt nach erneuter Anmeldung";
pub const UNSET_NOTE: &str = "Wert wird gelöscht (Windows-Standard)";
pub const ADMIN_NOTE: &str = "braucht Adminrechte";

/// Erlaubter Wert? Err = Plan abweisen (nur Origin::User), Ok(Some(grund)) = überspringen.
fn check_value(s: &SettingState, v: &PerfValue, origin: Origin) -> Result<Option<String>, String> {
    let bad = |what: &str| -> Result<Option<String>, String> {
        match origin {
            Origin::User => Err(format!("„{}“: {what}", s.label)),
            Origin::Restore => Ok(Some("Ungültiger Wert in der Sicherung – nicht angefasst.".into())),
        }
    };
    if s.kind == Kind::Info {
        return bad("wird nur angezeigt und nie geändert.");
    }
    let is_startup = s.group == Group::Startup;
    match (origin, v) {
        (Origin::User, PerfValue::Unset | PerfValue::Raw(_)) => bad("unerlaubter Wert."),
        (Origin::Restore, PerfValue::Unset) if !s.unsettable => bad("unerlaubter Wert."),
        (Origin::Restore, PerfValue::Unset) => Ok(None),
        (Origin::Restore, PerfValue::Raw(_)) if !is_startup => bad("unerlaubter Wert."),
        (Origin::Restore, PerfValue::Raw(_)) => match startup::approved_of(v) {
            Approved::Known { .. } => Ok(None),
            _ => bad("unerlaubter Wert."),
        },
        (_, PerfValue::Bool(_)) if s.kind == Kind::Toggle => Ok(None),
        (Origin::User, PerfValue::Num(n)) if s.kind == Kind::Minutes && TIMEOUTS.contains(n) => Ok(None),
        (Origin::Restore, PerfValue::Num(n)) if s.kind == Kind::Minutes && *n <= TIMEOUT_RESTORE_MAX => Ok(None),
        // Auswahl (Etappe 5): vom Frontend nur angebotene Werte, aus der Sicherung auch bekannte
        (Origin::User, PerfValue::Num(n)) if s.kind == Kind::Choice => match super::def(&s.id).map(|d| d.store) {
            Some(super::Store::RegChoice(c)) if c.offered.iter().any(|(x, _)| x == n) => Ok(None),
            _ => bad("unerlaubter Wert."),
        },
        (Origin::Restore, PerfValue::Num(n)) if s.kind == Kind::Choice => match super::def(&s.id).map(|d| d.store) {
            Some(super::Store::RegChoice(c)) if c.label(*n).is_some() => Ok(None),
            _ => bad("unerlaubter Wert."),
        },
        (_, PerfValue::Guid(g)) if s.kind == Kind::Mode && MODES.iter().any(|(m, _)| m == g) => Ok(None),
        (_, PerfValue::Guid(_)) if s.kind == Kind::Scheme => {
            if s.options.iter().any(|o| &o.value == v) {
                Ok(None)
            } else if origin == Origin::Restore {
                Ok(Some("Diesen Energiesparplan gibt es nicht mehr – Sys-Conf legt keine Pläne an.".into()))
            } else {
                bad("diesen Energiesparplan gibt es auf dem Gerät nicht.")
            }
        }
        _ => bad("unerlaubter Wert."),
    }
}

fn skip_missing(id: &str, to: PerfValue) -> Step {
    let label = startup::parse_id(id).map(|(_, n)| n.to_string()).unwrap_or_else(|| id.to_string());
    let group = if id.starts_with("startup:") { Group::Startup } else { super::def(id).map(|d| d.group).unwrap_or(Group::Extras) };
    Step {
        id: id.into(),
        label,
        group,
        from: None,
        to,
        from_text: "–".into(),
        to_text: "–".into(),
        action: Action::Skip,
        reason: "Gibt es auf diesem System nicht mehr.".into(),
        notes: Vec::new(),
        admin: false,
        ui_group: None,
    }
}

/// Ist-Zustand + Wunsch → Schritte. `now_ft` = Zeitstempel für StartupApproved (FILETIME).
pub fn plan_steps(states: &[SettingState], wishes: &[(String, PerfValue)], origin: Origin, now_ft: u64) -> Result<Vec<Step>, String> {
    for (i, (id, _)) in wishes.iter().enumerate() {
        if wishes[..i].iter().any(|(o, _)| o == id) {
            return Err(format!("Doppelte Einstellung im Plan: {id}"));
        }
    }
    let mut steps: Vec<(usize, Step)> = Vec::new();
    for (id, want) in wishes {
        let Some((pos, s)) = states.iter().enumerate().find(|(_, s)| &s.id == id) else {
            match origin {
                Origin::User if id.starts_with("startup:") => return Err("Diesen Autostart-Eintrag gibt es nicht (mehr). Bitte neu laden.".into()),
                Origin::User => return Err(format!("Unbekannte Einstellung: {id}")),
                Origin::Restore => {
                    steps.push((usize::MAX, skip_missing(id, want.clone())));
                    continue;
                }
            }
        };
        let mut step = Step {
            id: s.id.clone(),
            label: s.label.clone(),
            group: s.group,
            from: s.value.clone(),
            to: want.clone(),
            from_text: s.value.as_ref().map(|v| value_text(s, v)).unwrap_or_else(|| "nicht lesbar".into()),
            to_text: value_text(s, want),
            action: Action::Change,
            reason: String::new(),
            notes: Vec::new(),
            admin: s.admin,
            ui_group: s.ui_group.clone(),
        };
        if let Some(why) = check_value(s, want, origin)? {
            step.action = Action::Skip;
            step.reason = why;
            steps.push((pos, step));
            continue;
        }
        // Autostart: an/aus → fertige Bytes (nur Statusbit + Zeit ändern sich)
        if s.group == Group::Startup {
            if let PerfValue::Bool(b) = want {
                match s.value.as_ref().and_then(|v| startup::target(&startup::approved_of(v), *b, now_ft)) {
                    Some(t) => step.to = t,
                    None => {
                        step.action = Action::Skip;
                        step.reason = "Zustand unklar – Sys-Conf fasst den Eintrag nicht an.".into();
                        steps.push((pos, step));
                        continue;
                    }
                }
            }
        }
        // Vergleich: Rohwerte (Löschen/Bytes) gegen den Rohwert, sonst gegen den wirksamen Wert
        let current = match step.to {
            PerfValue::Unset | PerfValue::Raw(_) => s.value.as_ref(),
            _ => s.effective.as_ref(),
        };
        if current == Some(&step.to) {
            step.action = Action::Same;
            steps.push((pos, step));
            continue;
        }
        let skip = match s.avail {
            Avail::Ok => None,
            Avail::Policy => Some(if s.why.is_empty() { "Durch Richtlinie festgelegt.".to_string() } else { s.why.clone() }),
            Avail::Admin => Some("Braucht Adminrechte.".to_string()),
            Avail::Missing => Some(if s.why.is_empty() { "Gibt es auf diesem System nicht.".to_string() } else { s.why.clone() }),
            Avail::Unreadable => Some("Zustand nicht lesbar – wird nicht angefasst.".to_string()),
            Avail::Readonly => Some(s.why.clone()),
        };
        if let Some(why) = skip {
            step.action = Action::Skip;
            step.reason = why;
            steps.push((pos, step));
            continue;
        }
        if s.relogin {
            step.notes.push(RELOGIN_NOTE.into());
        }
        if step.to == PerfValue::Unset && s.group != Group::Startup {
            step.notes.push(UNSET_NOTE.into());
        }
        if s.admin {
            step.notes.push(ADMIN_NOTE.into());
        }
        steps.push((pos, step));
    }
    // Reihenfolge der Whitelist (z. B. Plan vor Modus)
    steps.sort_by_key(|(pos, _)| *pos);
    Ok(steps.into_iter().map(|(_, s)| s).collect())
}

/// Beschriftung für den Verlauf („Modus Leistung angewendet“, „2 Autostart-Einträge ausgeschaltet“).
pub fn label(steps: &[Step], mode: Option<ModeId>) -> String {
    let changed: Vec<&Step> = steps.iter().filter(|s| s.action == Action::Change).collect();
    if let Some(m) = mode {
        return format!("Modus {} angewendet", modes::label(m));
    }
    let n = changed.len();
    if n > 0 && changed.iter().all(|s| s.group == Group::Startup) {
        let off = changed.iter().filter(|s| matches!(startup::approved_of(&s.to), Approved::Known { enabled: false, .. })).count();
        let word = if n == 1 { "Autostart-Eintrag" } else { "Autostart-Einträge" };
        return match off {
            x if x == n => format!("{n} {word} ausgeschaltet"),
            0 => format!("{n} {word} eingeschaltet"),
            _ => format!("{n} {word} geändert"),
        };
    }
    format!("{n} {} geändert", if n == 1 { "Einstellung" } else { "Einstellungen" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf::power::{PowerInfo, SCHEME_BALANCED, SCHEME_HIGH};
    use crate::perf::startup::{test_entry, Source};
    use crate::perf::{build_state, def, power, Caps, Read};

    const NOW: u64 = 0x01db_0000_0000_0000;

    fn caps(admin: bool) -> Caps {
        Caps { admin, battery: true, power_mode: true, build: 26100, win11: true, balanced_active: true, hibernate: Some(true) }
    }

    fn st(id: &str, v: PerfValue, c: &Caps) -> SettingState {
        let d = def(id).unwrap();
        let info = PowerInfo { schemes: vec![(SCHEME_BALANCED.into(), "B".into()), (SCHEME_HIGH.into(), "H".into())], ..Default::default() };
        build_state(d, Read::Value(v), c, None, power::options(d, &info))
    }

    fn states(c: &Caps) -> Vec<SettingState> {
        vec![
            st("power.scheme", PerfValue::Guid(SCHEME_BALANCED.into()), c),
            st("power.mode.ac", PerfValue::Guid(power::MODE_BALANCED.into()), c),
            st("power.display.ac", PerfValue::Num(600), c),
            st("power.faststart", PerfValue::Bool(true), c),
            st("visual.dropshadow", PerfValue::Bool(true), c),
            st("visual.fontsmoothing", PerfValue::Bool(true), c),
            st("visual.transparency", PerfValue::Unset, c),
            st("extras.gamemode", PerfValue::Bool(true), c),
            startup::state(&test_entry(Source::Hkcu, "Spotify", PerfValue::Unset), c),
            startup::state(&test_entry(Source::Hklm, "Teams", PerfValue::Unset), c),
            startup::state(&test_entry(Source::Hkcu, "Kaputt", PerfValue::Raw("0400".into())), c),
        ]
    }

    fn w(id: &str, v: PerfValue) -> (String, PerfValue) {
        (id.into(), v)
    }

    #[test]
    fn nichts_zu_tun() {
        let c = caps(true);
        let steps = plan_steps(&states(&c), &[w("visual.dropshadow", PerfValue::Bool(true)), w("power.display.ac", PerfValue::Num(600))], Origin::User, NOW).unwrap();
        assert!(steps.iter().all(|s| s.action == Action::Same));
        assert_eq!(label(&steps, None), "0 Einstellungen geändert");
        // Transparenz fehlt (= Standard an) und „an“ gewünscht → nichts schreiben
        let steps = plan_steps(&states(&c), &[w("visual.transparency", PerfValue::Bool(true))], Origin::User, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Same);
    }

    #[test]
    fn aenderung_mit_texten() {
        let c = caps(true);
        let steps = plan_steps(&states(&c), &[w("visual.dropshadow", PerfValue::Bool(false)), w("power.display.ac", PerfValue::Num(300))], Origin::User, NOW).unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].id, "power.display.ac", "Whitelist-Reihenfolge");
        assert_eq!((steps[0].from_text.as_str(), steps[0].to_text.as_str()), ("10 Min", "5 Min"));
        assert_eq!(steps[1].action, Action::Change);
        assert_eq!((steps[1].from_text.as_str(), steps[1].to_text.as_str()), ("an", "aus"));
        assert_eq!(label(&steps, Some(ModeId::Performance)), "Modus Leistung angewendet");
        assert_eq!(label(&steps, None), "2 Einstellungen geändert");
    }

    #[test]
    fn whitelist_weist_ab() {
        let c = caps(true);
        let s = states(&c);
        assert!(plan_steps(&s, &[w("gibts.nicht", PerfValue::Bool(true))], Origin::User, NOW).is_err(), "unbekannte ID");
        assert!(plan_steps(&s, &[w("power.display.ac", PerfValue::Num(240))], Origin::User, NOW).is_err(), "nicht in der Liste");
        assert!(plan_steps(&s, &[w("power.display.ac", PerfValue::Bool(true))], Origin::User, NOW).is_err(), "falscher Typ");
        assert!(plan_steps(&s, &[w("visual.dropshadow", PerfValue::Unset)], Origin::User, NOW).is_err(), "Löschen nur beim Rückgängig");
        assert!(plan_steps(&s, &[w("visual.dropshadow", PerfValue::Raw("02".into()))], Origin::User, NOW).is_err());
        assert!(plan_steps(&s, &[w("power.mode.ac", PerfValue::Guid("11111111-1111-1111-1111-111111111111".into()))], Origin::User, NOW).is_err());
        assert!(plan_steps(&s, &[w("power.scheme", PerfValue::Guid(power::SCHEME_SAVER.into()))], Origin::User, NOW).is_err(), "nur vorhandene Pläne");
        assert!(plan_steps(&s, &[w("visual.fontsmoothing", PerfValue::Bool(false))], Origin::User, NOW).is_err(), "ClearType nie");
        assert!(plan_steps(&s, &[w("startup:hkcu:Gibtsnicht", PerfValue::Bool(false))], Origin::User, NOW).is_err());
        assert!(plan_steps(&s, &[w("visual.dropshadow", PerfValue::Bool(false)), w("visual.dropshadow", PerfValue::Bool(true))], Origin::User, NOW).is_err(), "doppelt");
    }

    #[test]
    fn richtlinie_admin_fehlende_funktion() {
        let c = caps(false);
        let mut s = states(&c);
        // Adminpflicht ohne Rechte → überspringen
        let steps = plan_steps(&s, &[w("power.faststart", PerfValue::Bool(false)), w("startup:hklm:Teams", PerfValue::Bool(false))], Origin::User, NOW).unwrap();
        assert!(steps.iter().all(|x| x.action == Action::Skip && x.reason.contains("Adminrechte")));
        // Richtlinie
        let i = s.iter().position(|x| x.id == "extras.gamemode").unwrap();
        s[i].avail = Avail::Policy;
        s[i].why = "Durch Richtlinie festgelegt".into();
        let steps = plan_steps(&s, &[w("extras.gamemode", PerfValue::Bool(false))], Origin::User, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Skip);
        assert!(steps[0].reason.contains("Richtlinie"));
        // fehlende Funktion (Energiemodus unter Windows 10)
        let mut s10 = states(&Caps { build: 19045, ..c });
        s10[1] = build_state(def("power.mode.ac").unwrap(), Read::Missing("Gibt es erst ab Windows 11.".into()), &Caps { build: 19045, ..c }, None, vec![]);
        let steps = plan_steps(&s10, &[w("power.mode.ac", PerfValue::Guid(power::MODE_PERFORMANCE.into()))], Origin::User, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Skip);
        assert!(steps[0].reason.contains("Windows 11"));
    }

    #[test]
    fn autostart_aus_und_an() {
        let c = caps(true);
        let s = states(&c);
        let steps = plan_steps(&s, &[w("startup:hkcu:Spotify", PerfValue::Bool(false))], Origin::User, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Change);
        assert_eq!(steps[0].to_text, "ausgeschaltet");
        assert!(steps[0].notes.iter().any(|n| n == RELOGIN_NOTE));
        let PerfValue::Raw(h) = &steps[0].to else { panic!() };
        assert!(h.starts_with("03000000"));
        assert_eq!(label(&steps, None), "1 Autostart-Eintrag ausgeschaltet");
        // schon an → nichts zu tun
        let steps = plan_steps(&s, &[w("startup:hkcu:Spotify", PerfValue::Bool(true))], Origin::User, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Same);
        // unklares Format → nicht anfassen
        let steps = plan_steps(&s, &[w("startup:hkcu:Kaputt", PerfValue::Bool(false))], Origin::User, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Skip);
    }

    #[test]
    fn rueckgaengig_loescht_nicht_gesetzte_werte() {
        let c = caps(true);
        let mut s = states(&c);
        // Transparenz wurde von Sys-Conf auf 0 gesetzt, war vorher „nicht gesetzt“
        let i = s.iter().position(|x| x.id == "visual.transparency").unwrap();
        s[i] = st("visual.transparency", PerfValue::Bool(false), &c);
        let steps = plan_steps(&s, &[w("visual.transparency", PerfValue::Unset)], Origin::Restore, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Change);
        assert_eq!(steps[0].to, PerfValue::Unset);
        assert!(steps[0].notes.iter().any(|n| n == UNSET_NOTE));
        assert!(steps[0].to_text.contains("nicht gesetzt"));
        // Autostart: Wert löschen = wieder an (wie vorher)
        let s2 = vec![startup::state(&test_entry(Source::Hkcu, "Spotify", PerfValue::Raw("030000000000000000000000".into())), &c)];
        let steps = plan_steps(&s2, &[w("startup:hkcu:Spotify", PerfValue::Unset)], Origin::Restore, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Change);
        // Unset nie für SPI/Energie (nur Registry-Werte)
        let steps = plan_steps(&s, &[w("visual.dropshadow", PerfValue::Unset)], Origin::Restore, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Skip);
        // verschwundener Eintrag / Plan → überspringen statt Fehler
        let steps = plan_steps(&s, &[w("startup:hkcu:Weg", PerfValue::Unset), w("power.scheme", PerfValue::Guid(power::SCHEME_SAVER.into()))], Origin::Restore, NOW).unwrap();
        assert!(steps.iter().all(|x| x.action == Action::Skip));
        // ungewöhnliche Zeit beim Zurücksetzen erlaubt
        let steps = plan_steps(&s, &[w("power.display.ac", PerfValue::Num(240))], Origin::Restore, NOW).unwrap();
        assert_eq!(steps[0].action, Action::Change);
    }
}
