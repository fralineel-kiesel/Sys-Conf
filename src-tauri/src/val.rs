//! Ein ausgelesener Wert und sein Zustand – für alle Reiter des Moduls „Infos“.
//!
//! Regel aus CLAUDE.md: Schlägt ein einzelner Wert fehl, steht dort „nicht verfügbar“
//! (Grund im Tooltip) – nie eine Fehlerseite für den ganzen Reiter. Darum trägt jeder
//! Wert seinen Zustand selbst mit:
//!
//! * `ok`    – Wert vorhanden
//! * `na`    – nicht verfügbar, mit Grund (Tooltip)
//! * `empty` – „nicht hinterlegt“: Der Hersteller hat einen Platzhalter eingetragen
//!   („To Be Filled By O.E.M.“, „Default string“, nur Nullen …). Rohtext im Tooltip.
//! * `admin` – braucht Adminrechte
//!
//! Als JSON: `{"s":"ok","v":…}`, `{"s":"na","why":"…"}`, `{"s":"empty","raw":"…"}`, `{"s":"admin"}`.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "s", rename_all = "lowercase")]
pub enum Val<T> {
    Ok { v: T },
    Na { why: String },
    Empty { raw: String },
    /// Zurzeit liefert jede Quelle in Etappe 1 ihre Werte ohne Adminrechte – der Zustand
    /// bleibt für spätere Werte (Frontend und Mock `?info=partial` zeigen ihn schon).
    #[allow(dead_code)]
    Admin,
}

impl<T> Val<T> {
    pub fn ok(v: T) -> Self {
        Val::Ok { v }
    }
    pub fn na(why: impl Into<String>) -> Self {
        Val::Na { why: why.into() }
    }
    pub fn value(&self) -> Option<&T> {
        match self {
            Val::Ok { v } => Some(v),
            _ => None,
        }
    }
    /// Wert umwandeln, Zustand behalten.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Val<U> {
        match self {
            Val::Ok { v } => Val::Ok { v: f(v) },
            Val::Na { why } => Val::Na { why },
            Val::Empty { raw } => Val::Empty { raw },
            Val::Admin => Val::Admin,
        }
    }
}

impl<T> From<Result<T, String>> for Val<T> {
    fn from(r: Result<T, String>) -> Self {
        match r {
            Ok(v) => Val::ok(v),
            Err(e) => Val::na(e),
        }
    }
}

/// Text aus SMBIOS/Registry → Val: leer = nicht verfügbar, Platzhalter = nicht hinterlegt.
pub fn text(raw: Option<&str>, missing: &str) -> Val<String> {
    match raw.map(clean) {
        None => Val::na(missing),
        Some(s) if s.is_empty() => Val::Empty { raw: String::new() },
        Some(s) if is_placeholder(&s) => Val::Empty { raw: s },
        Some(s) => Val::ok(s),
    }
}

/// Steuerzeichen weg, Leerraum zusammenfassen (manche Firmware füllt mit Leerzeichen auf).
pub fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Platzhalter, die Hersteller statt echter Werte eintragen (bei Billig-Mini-PCs und
/// Eigenbau-Rechnern Alltag). Verglichen wird ohne Gross/Klein und ohne Satzzeichen am Rand.
const PLACEHOLDERS: &[&str] = &[
    "to be filled by o.e.m.",
    "to be filled by oem",
    "to be filled",
    "default string",
    "default",
    "system serial number",
    "system manufacturer",
    "system product name",
    "system version",
    "system sku",
    "system name",
    "base board serial number",
    "base board manufacturer",
    "base board product name",
    "baseboard serial number",
    "chassis serial number",
    "chassis manufacturer",
    "type1productconfigid",
    "type2 - board serial number",
    "not specified",
    "not applicable",
    "not available",
    "none",
    "n/a",
    "na",
    "null",
    "unknown",
    "invalid",
    "empty",
    "oem",
    "o.e.m.",
    "oem_serial",
    "serial number",
    "serial",
    "sn",
    "0123456789",
    "123456789",
    "1234567890",
    "12345678",
    "xxxxxxxx",
];

/// Ist das ein Platzhalter statt eines echten Werts?
pub fn is_placeholder(raw: &str) -> bool {
    let s = clean(raw);
    if s.is_empty() {
        return true;
    }
    let lower = s.to_lowercase();
    if PLACEHOLDERS.contains(&lower.as_str()) {
        return true;
    }
    // Nur ein und dasselbe Zeichen (Leerzeichen, Punkte, Striche ignoriert):
    // "00000000", "FFFFFFFF", "XXXX", "0000-0000" …
    let core: Vec<char> = lower.chars().filter(|c| !matches!(c, ' ' | '-' | '.' | '_' | ':')).collect();
    if core.is_empty() {
        return true;
    }
    if core.iter().all(|&c| c == core[0]) && matches!(core[0], '0' | 'f' | 'x' | '*' | '?' | '#') {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platzhalter_der_hersteller() {
        for p in [
            "To Be Filled By O.E.M.",
            "to be filled by o.e.m.",
            "Default string",
            "System Serial Number",
            "System manufacturer",
            "System Product Name",
            "Not Specified",
            "None",
            "N/A",
            "0123456789",
            "00000000",
            "0000-0000-0000",
            "FFFFFFFF",
            "ffff",
            "   ",
            "",
            "Type2 - Board Serial Number",
            "  Default string  ",
        ] {
            assert!(is_placeholder(p), "„{p}“ sollte ein Platzhalter sein");
        }
    }

    #[test]
    fn echte_werte_sind_keine_platzhalter() {
        for p in [
            "PF4K2M9X",
            "LENOVO",
            "ThinkPad E14 Gen 5",
            "21JK0047GE",
            "5CD2341XYZ",
            "0F0E1D",
            "Micro-Star International Co., Ltd.",
            "BKCF3K90",
            "100",
            "F00F",
            "Default Model 7",
        ] {
            assert!(!is_placeholder(p), "„{p}“ ist ein echter Wert");
        }
    }

    #[test]
    fn text_zustaende() {
        assert_eq!(text(Some("  HP  "), "x"), Val::ok("HP".to_string()));
        assert_eq!(text(None, "fehlt"), Val::na("fehlt"));
        assert_eq!(text(Some("To Be Filled By O.E.M."), "x"), Val::Empty { raw: "To Be Filled By O.E.M.".into() });
        assert_eq!(text(Some(""), "x"), Val::Empty { raw: String::new() });
        assert_eq!(text(Some("Dell\u{0}Inc."), "x"), Val::ok("Dell Inc.".to_string()), "Steuerzeichen weg");
    }

    #[test]
    fn json_format() {
        assert_eq!(serde_json::to_string(&Val::ok(5)).unwrap(), r#"{"s":"ok","v":5}"#);
        assert_eq!(serde_json::to_string(&Val::<u8>::na("weg")).unwrap(), r#"{"s":"na","why":"weg"}"#);
        assert_eq!(serde_json::to_string(&Val::<u8>::Admin).unwrap(), r#"{"s":"admin"}"#);
        assert_eq!(serde_json::to_string(&Val::<u8>::Empty { raw: "0".into() }).unwrap(), r#"{"s":"empty","raw":"0"}"#);
    }
}
