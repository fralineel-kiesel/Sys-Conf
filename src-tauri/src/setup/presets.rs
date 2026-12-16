//! Presets: kleine JSON-Dateien (`*.sysconf-preset.json`), die festhalten, was **vorgemerkt** werden soll.
//!
//! Presets sind **Daten, keine Programme** (CLAUDE.md, Regel 16). Sie können nichts anderes enthalten als
//! IDs aus den drei Whitelists: Einstellungs-ID + erlaubter Wert, ID der festen Apps-Liste, kuratierte
//! oder gültig formatierte winget-ID. Weil ein Preset auf einem USB-Stick liegen und aus fremden Händen
//! stammen kann: streng parsen, tolerant reagieren.
//! * Dateigrösse höchstens `MAX_BYTES`, höchstens `MAX_ENTRIES` Einträge, Längen begrenzt.
//! * Nur bekannte Felder werden gelesen; Unbekanntes (Felder, IDs, Werte, Pfade, Befehle, URLs) wird
//!   **nie** ausgeführt, sondern als „unbekannt, übersprungen“ gemeldet.
//! * Kaputte Datei → verständliche Meldung; neueres `format` → „von einer neueren Sys-Conf-Version“.
//! * Ein Preset führt nie etwas aus – „Preset vormerken“ füllt nur die Vorgemerkt-Leiste.
//! * Keine Gerätekennung, kein Benutzername, keine Pfade in Presets.
//! * Ordner `Presets` im Datenordner (portabel `Sys-Conf-Daten\Presets`, sonst `%APPDATA%\Sys-Conf\Presets`).

use super::{appx, settings, winget};
use crate::perf::{self, Kind, PerfValue, Store};
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub const FORMAT: u64 = 1;
pub const MAX_BYTES: usize = 256 * 1024;
pub const MAX_ENTRIES: usize = 500;
pub const SUFFIX: &str = ".sysconf-preset.json";
pub const DIR_NAME: &str = "Presets";
pub const BUILTIN_ID: &str = "builtin:fresh";
const MAX_FILES: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetSetting {
    pub id: String,
    pub value: PerfValue,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetProgram {
    pub id: String,
    /// steht in der kuratierten Liste (sonst: „aus dem Preset, nicht von Sys-Conf geprüft“)
    pub curated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    /// „Einstellung“, „App“, „Programm“, „Feld“
    pub what: String,
    /// gekürzter, bereinigter Inhalt (nur zur Anzeige)
    pub value: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    pub description: String,
    pub settings: Vec<PresetSetting>,
    pub apps: Vec<String>,
    pub programs: Vec<PresetProgram>,
    /// unbekannt, übersprungen
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    TooBig,
    Broken(String),
    TooNew(u64),
    TooMany,
}

impl ParseError {
    pub fn text(&self) -> String {
        match self {
            ParseError::TooBig => format!("Die Datei ist zu gross (höchstens {} KB) – nicht geladen.", MAX_BYTES / 1024),
            ParseError::Broken(w) => format!("Die Datei ist kein gültiges Preset: {w}"),
            ParseError::TooNew(v) => format!("Dieses Preset stammt von einer neueren Sys-Conf-Version (Format {v}) – bitte Sys-Conf aktualisieren."),
            ParseError::TooMany => format!("Das Preset hat zu viele Einträge (höchstens {MAX_ENTRIES}) – nicht geladen."),
        }
    }
}

fn shown(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    appx::short(&s)
}

fn skip(out: &mut Vec<Skipped>, what: &str, v: &Value, reason: &str) {
    if out.len() < MAX_ENTRIES {
        out.push(Skipped { what: what.into(), value: shown(v), reason: reason.into() });
    }
}

fn text_field(o: &Map<String, Value>, key: &str, max: usize) -> Result<String, ParseError> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) if s.chars().count() <= max => Ok(s.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()),
        Some(Value::String(_)) => Err(ParseError::Broken(format!("„{key}“ ist zu lang."))),
        Some(_) => Err(ParseError::Broken(format!("„{key}“ muss ein Text sein."))),
    }
}

fn array<'a>(o: &'a Map<String, Value>, key: &str) -> Result<&'a [Value], ParseError> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(a)) => Ok(a),
        Some(_) => Err(ParseError::Broken(format!("„{key}“ muss eine Liste sein."))),
    }
}

/// Einstellungs-IDs, die ein Preset-Eintrag meint (eine ID oder eine Zeilengruppe wie „extras.suggested“).
fn setting_ids(id: &str) -> Vec<&'static perf::Def> {
    if let Some(d) = perf::def(id) {
        return if settings::allowed_in_setup(id) { vec![d] } else { Vec::new() };
    }
    perf::defs().filter(|d| d.ui_group == Some(id) && settings::allowed_in_setup(d.id)).collect()
}

/// Wert passend zur Art der Einstellung? (Nur angebotene Werte – nie „löschen“.)
fn setting_value(d: &perf::Def, v: &Value) -> Option<PerfValue> {
    match (d.kind, v) {
        (Kind::Toggle, Value::Bool(b)) => Some(PerfValue::Bool(*b)),
        (Kind::Choice, Value::Number(n)) => {
            let n = u32::try_from(n.as_u64()?).ok()?;
            match d.store {
                Store::RegChoice(c) if c.offered.iter().any(|(x, _)| *x == n) => Some(PerfValue::Num(n)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Preset aus Bytes (rein, getestet). Err nur bei kaputter/zu grosser/zu neuer Datei – einzelne
/// unbekannte Einträge landen in `skipped`.
pub fn parse(bytes: &[u8]) -> Result<Preset, ParseError> {
    if bytes.len() > MAX_BYTES {
        return Err(ParseError::TooBig);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| ParseError::Broken("keine UTF-8-Textdatei.".into()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let root: Value = serde_json::from_str(text).map_err(|e| ParseError::Broken(format!("JSON fehlerhaft (Zeile {}).", e.line())))?;
    let Value::Object(o) = root else { return Err(ParseError::Broken("Oberste Ebene ist kein Objekt.".into())) };
    let format = match o.get("format") {
        Some(Value::Number(n)) => n.as_u64().ok_or_else(|| ParseError::Broken("„format“ ist keine ganze Zahl.".into()))?,
        Some(_) => return Err(ParseError::Broken("„format“ ist keine Zahl.".into())),
        None => return Err(ParseError::Broken("„format“ fehlt.".into())),
    };
    if format == 0 {
        return Err(ParseError::Broken("„format“ 0 gibt es nicht.".into()));
    }
    if format > FORMAT {
        return Err(ParseError::TooNew(format));
    }
    let name = text_field(&o, "name", 80)?;
    let description = text_field(&o, "beschreibung", 300)?;
    let set_list = array(&o, "einstellungen")?;
    let app_list = array(&o, "apps_entfernen")?;
    let prog_list = array(&o, "programme")?;
    if set_list.len() + app_list.len() + prog_list.len() > MAX_ENTRIES {
        return Err(ParseError::TooMany);
    }
    let mut p = Preset { name: if name.is_empty() { "Ohne Namen".into() } else { name }, description, settings: Vec::new(), apps: Vec::new(), programs: Vec::new(), skipped: Vec::new() };
    for k in o.keys() {
        if !matches!(k.as_str(), "format" | "name" | "beschreibung" | "einstellungen" | "apps_entfernen" | "programme") {
            skip(&mut p.skipped, "Feld", &Value::String(k.clone()), "unbekanntes Feld – ignoriert");
        }
    }
    // Einstellungen: { "id": "...", "wert": true }
    for e in set_list {
        let (Some(Value::String(id)), Some(val)) = (e.get("id"), e.get("wert")) else {
            skip(&mut p.skipped, "Einstellung", e, "unbekannt, übersprungen (erwartet: id und wert)");
            continue;
        };
        let defs = setting_ids(id);
        if defs.is_empty() {
            skip(&mut p.skipped, "Einstellung", &Value::String(id.clone()), "unbekannt, übersprungen");
            continue;
        }
        let mut added = false;
        for d in defs {
            let Some(value) = setting_value(d, val) else {
                skip(&mut p.skipped, "Einstellung", e, "ungültiger Wert, übersprungen");
                break;
            };
            if p.settings.iter().any(|s| s.id == d.id) {
                skip(&mut p.skipped, "Einstellung", &Value::String(id.clone()), "doppelt, übersprungen");
                break;
            }
            p.settings.push(PresetSetting { id: d.id.into(), value });
            added = true;
        }
        let _ = added;
    }
    // Apps: "solitaire"
    for e in app_list {
        match e {
            Value::String(id) if appx::app(id).is_some() => {
                if p.apps.contains(id) {
                    skip(&mut p.skipped, "App", e, "doppelt, übersprungen");
                } else {
                    p.apps.push(id.clone());
                }
            }
            _ => skip(&mut p.skipped, "App", e, "unbekannt, übersprungen"),
        }
    }
    // Programme: { "id": "7zip.7zip" } oder "7zip.7zip"
    for e in prog_list {
        let id = match e {
            Value::String(s) => Some(s),
            Value::Object(m) => match m.get("id") {
                Some(Value::String(s)) => Some(s),
                _ => None,
            },
            _ => None,
        };
        let Some(id) = id else {
            skip(&mut p.skipped, "Programm", e, "unbekannt, übersprungen (erwartet: id)");
            continue;
        };
        if p.programs.iter().any(|x| x.id.eq_ignore_ascii_case(&winget::canonical(id))) {
            skip(&mut p.skipped, "Programm", e, "doppelt, übersprungen");
        } else if let Some(c) = winget::curated(id) {
            p.programs.push(PresetProgram { id: c.id.into(), curated: true });
        } else if winget::valid_custom_id(id) {
            p.programs.push(PresetProgram { id: id.clone(), curated: false });
        } else {
            skip(&mut p.skipped, "Programm", &Value::String(id.clone()), "ungültige Paket-ID, wird nie ausgeführt");
        }
    }
    Ok(p)
}

/// Auswahl als Preset-Datei (JSON). Prüft dieselben Regeln wie `parse` – was nicht durchkommt, bleibt weg.
pub fn to_json(name: &str, description: &str, settings: &[(String, PerfValue)], apps: &[String], programs: &[String]) -> Result<String, String> {
    let mut set = Vec::new();
    for (id, v) in settings {
        let Some(d) = perf::def(id).filter(|_| settings::allowed_in_setup(id)) else { continue };
        let wert = match (d.kind, v) {
            (Kind::Toggle, PerfValue::Bool(b)) => Value::Bool(*b),
            (Kind::Choice, PerfValue::Num(n)) => Value::from(*n),
            _ => continue,
        };
        set.push(serde_json::json!({ "id": id, "wert": wert }));
    }
    let apps: Vec<&String> = apps.iter().filter(|a| appx::app(a).is_some()).collect();
    let progs: Vec<Value> = programs.iter().filter(|p| winget::valid_custom_id(p)).map(|p| serde_json::json!({ "id": p })).collect();
    if set.len() + apps.len() + progs.len() > MAX_ENTRIES {
        return Err("Zu viele Einträge für ein Preset.".into());
    }
    let clean = |s: &str, max: usize| -> String { s.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string() };
    let v = serde_json::json!({
        "format": FORMAT,
        "name": clean(name, 80),
        "beschreibung": clean(description, 300),
        "einstellungen": set,
        "apps_entfernen": apps,
        "programme": progs,
    });
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

/// Das mitgelieferte Beispiel (fest eingebaut, nicht veränderbar). Nur Belegtes, ohne Xbox, Copilot,
/// Smartphone-Link, To Do und ohne Programme (die wählt man selbst).
pub const BUILTIN_JSON: &str = r#"{
  "format": 1,
  "name": "Frischer Laptop (Vorschlag)",
  "beschreibung": "Vorschlag von Sys-Conf: Datenschutz-Schalter aus, Dateiendungen sichtbar, unkritische Apps entfernen. Keine Programme.",
  "einstellungen": [
    { "id": "privacy.advertising_id", "wert": false },
    { "id": "privacy.tailored", "wert": false },
    { "id": "privacy.inking", "wert": false },
    { "id": "privacy.language_list", "wert": false },
    { "id": "explorer.file_ext", "wert": true }
  ],
  "apps_entfernen": ["solitaire", "bing_news", "bing_weather", "tips", "clipchamp", "teams_personal", "feedback_hub", "power_automate"],
  "programme": []
}"#;

pub fn builtin() -> Preset {
    parse(BUILTIN_JSON.as_bytes()).unwrap_or(Preset { name: "Frischer Laptop (Vorschlag)".into(), description: String::new(), settings: Vec::new(), apps: Vec::new(), programs: Vec::new(), skipped: Vec::new() })
}

// ---------------------------------------------------------------------------
// Dateinamen (rein, getestet)
// ---------------------------------------------------------------------------

/// Nur Buchstaben, Ziffern, Leerzeichen und `. _ -`; keine reservierten Namen; mit Endung.
pub fn file_name(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '.' | '_' | '-') { c } else { ' ' }).collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut s: String = s.trim_matches(|c: char| c == '.' || c == ' ').chars().take(60).collect();
    s = s.trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() {
        s = "Preset".into();
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        s = format!("Preset {s}");
    }
    format!("{s}{SUFFIX}")
}

/// Ist das ein schlichter Preset-Dateiname (kein Pfad)? Für Namen, die vom Frontend zurückkommen.
pub fn is_plain_file(f: &str) -> bool {
    f.ends_with(SUFFIX) && f.len() <= 120 && !f.contains(['\\', '/', ':', '\0']) && !f.starts_with('.') && file_name(f.strip_suffix(SUFFIX).unwrap_or("")) == f
}

/// Freier Name mit „ 2“, „ 3“ … falls belegt (Klammern sind in Dateinamen nicht erlaubt).
pub fn free_name(name: &str, exists: &dyn Fn(&str) -> bool) -> String {
    let first = file_name(name);
    if !exists(&first) {
        return first;
    }
    let stem = first.strip_suffix(SUFFIX).unwrap_or(&first).to_string();
    for i in 2..1000 {
        let f = file_name(&format!("{stem} {i}"));
        if !exists(&f) {
            return f;
        }
    }
    file_name(&format!("{stem} {}", crate::checks::fmt::now_unix()))
}

// ---------------------------------------------------------------------------
// Ordner (dünne Dateischicht)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetInfo {
    /// Dateiname bzw. `builtin:fresh`
    pub file: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    pub settings: usize,
    pub apps: usize,
    pub programs: usize,
    /// Datei kaputt/zu neu → Grund (Preset nicht verwendbar)
    pub error: Option<String>,
}

fn info_of(file: &str, p: &Preset, builtin: bool) -> PresetInfo {
    PresetInfo { file: file.into(), name: p.name.clone(), description: p.description.clone(), builtin, settings: p.settings.len(), apps: p.apps.len(), programs: p.programs.len(), error: None }
}

pub fn dir() -> Result<PathBuf, String> {
    Ok(crate::paths::data_dir()?.join(DIR_NAME))
}

fn read_limited(path: &Path) -> Result<Vec<u8>, ParseError> {
    use std::io::Read;
    let f = std::fs::File::open(path).map_err(|e| ParseError::Broken(format!("nicht lesbar ({}).", crate::report::io_error_text(&e))))?;
    let mut buf = Vec::new();
    f.take(MAX_BYTES as u64 + 1).read_to_end(&mut buf).map_err(|e| ParseError::Broken(format!("nicht lesbar ({}).", crate::report::io_error_text(&e))))?;
    if buf.len() > MAX_BYTES {
        return Err(ParseError::TooBig);
    }
    Ok(buf)
}

/// Alle Presets: zuerst das mitgelieferte, dann die Dateien im Ordner (Name sortiert).
pub fn list() -> Vec<PresetInfo> {
    let mut out = vec![info_of(BUILTIN_ID, &builtin(), true)];
    let Ok(d) = dir() else { return out };
    let Ok(rd) = std::fs::read_dir(&d) else { return out };
    let mut files: Vec<String> = rd.flatten().filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)).map(|e| e.file_name().to_string_lossy().to_string()).filter(|f| is_plain_file(f)).take(MAX_FILES).collect();
    files.sort_by_key(|f| f.to_lowercase());
    for f in files {
        match read_limited(&d.join(&f)).and_then(|b| parse(&b)) {
            Ok(p) => out.push(info_of(&f, &p, false)),
            Err(e) => out.push(PresetInfo { file: f.clone(), name: f.trim_end_matches(SUFFIX).into(), description: String::new(), builtin: false, settings: 0, apps: 0, programs: 0, error: Some(e.text()) }),
        }
    }
    out
}

/// Preset laden (zum Vormerken). Nur das eingebaute oder ein schlichter Dateiname im Preset-Ordner.
pub fn load(file: &str) -> Result<Preset, String> {
    if file == BUILTIN_ID {
        return Ok(builtin());
    }
    if !is_plain_file(file) {
        return Err("Unbekanntes Preset.".into());
    }
    let path = dir()?.join(file);
    read_limited(&path).and_then(|b| parse(&b)).map_err(|e| e.text())
}

/// Auswahl speichern. `overwrite = false` und Datei vorhanden → Err mit „EXISTS:“ (Frontend fragt nach).
pub fn save(name: &str, json: &str, overwrite: bool) -> Result<PresetInfo, String> {
    let d = dir()?;
    std::fs::create_dir_all(&d).map_err(|e| format!("Der Ordner „Presets“ lässt sich nicht anlegen ({}).", crate::report::io_error_text(&e)))?;
    let f = file_name(name);
    let path = d.join(&f);
    if path.exists() && !overwrite {
        return Err(format!("EXISTS:{f}"));
    }
    crate::report::write_atomic(&path, json.as_bytes())?;
    let p = load(&f)?;
    Ok(info_of(&f, &p, false))
}

/// Gewählte Datei prüfen und in den Preset-Ordner kopieren (nie überschreiben).
/// Rückgabe: Info + Anzahl übersprungener (unbekannter) Einträge.
pub fn import_from(path: &Path) -> Result<(PresetInfo, usize), String> {
    let bytes = read_limited(path).map_err(|e| e.text())?;
    let p = parse(&bytes).map_err(|e| e.text())?;
    let d = dir()?;
    std::fs::create_dir_all(&d).map_err(|e| format!("Der Ordner „Presets“ lässt sich nicht anlegen ({}).", crate::report::io_error_text(&e)))?;
    let f = free_name(&p.name, &|f| d.join(f).exists());
    // Die geprüfte Datei wird neu geschrieben (nicht roh kopiert): nur Bekanntes kommt mit
    let settings: Vec<(String, PerfValue)> = p.settings.iter().map(|s| (s.id.clone(), s.value.clone())).collect();
    let progs: Vec<String> = p.programs.iter().map(|x| x.id.clone()).collect();
    let json = to_json(&p.name, &p.description, &settings, &p.apps, &progs)?;
    crate::report::write_atomic(&d.join(&f), json.as_bytes())?;
    Ok((info_of(&f, &p, false), p.skipped.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(json: &str) -> Preset {
        parse(json.as_bytes()).unwrap()
    }

    #[test]
    fn von_hand_eintraege_nie_im_preset() {
        // „Von Hand installieren“ (Etappe 6) und Link-IDs sind keine winget-IDs → übersprungen, nie vorgemerkt
        let mut ids: Vec<&str> = crate::links::LINKS.iter().map(|l| l.id).collect();
        ids.extend(["hand-sophos-endpoint", "hand-sophos-connect", "hand-starface", "hand-pcmanager", "https://central.sophos.com"]);
        let progs = ids.iter().map(|i| format!("{{\"id\":\"{i}\"}}")).collect::<Vec<_>>().join(",");
        let p = ok(&format!(r#"{{"format":1,"programme":[{progs}]}}"#));
        assert!(p.programs.is_empty(), "{:?}", p.programs);
        assert_eq!(p.skipped.len(), ids.len());
    }

    #[test]
    fn beispiel_ohne_neue_programme() {
        // WizTree, Everything, iTunes kommen nicht ins mitgelieferte Preset (Etappe 6)
        for id in ["WizTree", "Everything", "iTunes"] {
            assert!(!BUILTIN_JSON.contains(id), "{id}");
        }
        assert!(builtin().programs.is_empty());
    }

    #[test]
    fn altes_firefox_preset_installiert_deutsch() {
        // Presets vor Etappe 7 enthalten „Mozilla.Firefox“ (englische Ausgabe) – sie funktionieren weiter
        let p = ok(r#"{"format":1,"programme":[{"id":"Mozilla.Firefox"},"7zip.7zip"]}"#);
        assert_eq!(p.programs[0], PresetProgram { id: "Mozilla.Firefox.de".into(), curated: true });
        assert!(p.skipped.is_empty(), "{:?}", p.skipped);
        // alte und neue ID im selben Preset = doppelt
        let p = ok(r#"{"format":1,"programme":["Mozilla.Firefox.de","mozilla.firefox"]}"#);
        assert_eq!(p.programs.len(), 1);
        assert_eq!(p.skipped.len(), 1);
    }

    #[test]
    fn gueltig() {
        let p = ok(r#"{"format":1,"name":"Test","beschreibung":"x","einstellungen":[{"id":"privacy.advertising_id","wert":false},{"id":"taskbar.search","wert":1}],"apps_entfernen":["solitaire","clipchamp"],"programme":[{"id":"7zip.7zip"},"Vendor.Tool"]}"#);
        assert_eq!(p.name, "Test");
        assert_eq!(p.settings.len(), 2);
        assert_eq!(p.settings[1].value, PerfValue::Num(1));
        assert_eq!(p.apps, ["solitaire", "clipchamp"]);
        assert_eq!(p.programs, [PresetProgram { id: "7zip.7zip".into(), curated: true }, PresetProgram { id: "Vendor.Tool".into(), curated: false }]);
        assert!(p.skipped.is_empty(), "{:?}", p.skipped);
        // Byte-Order-Mark ist erlaubt, leere Listen auch
        let p = ok("\u{feff}{\"format\":1}");
        assert_eq!(p.name, "Ohne Namen");
    }

    #[test]
    fn eingebautes_beispiel_ist_sauber() {
        let p = parse(BUILTIN_JSON.as_bytes()).unwrap();
        assert!(p.skipped.is_empty(), "{:?}", p.skipped);
        assert!(p.programs.is_empty(), "keine Programme im Beispiel");
        for no in ["xbox", "xbox_gamebar", "copilot", "phone_link", "todo"] {
            assert!(!p.apps.iter().any(|a| a == no), "{no} gehört nicht ins Beispiel");
        }
        assert!(p.name.contains("Vorschlag"));
        assert_eq!(builtin(), p);
    }

    #[test]
    fn zu_gross_kaputt_falsche_typen() {
        let big = format!(r#"{{"format":1,"name":"{}"}}"#, "x".repeat(MAX_BYTES));
        assert_eq!(parse(big.as_bytes()), Err(ParseError::TooBig));
        assert!(matches!(parse(b"{nicht json"), Err(ParseError::Broken(_))));
        assert!(matches!(parse(b"[1,2]"), Err(ParseError::Broken(_))));
        assert!(matches!(parse(b"{}"), Err(ParseError::Broken(_))), "format fehlt");
        assert!(matches!(parse(br#"{"format":"1"}"#), Err(ParseError::Broken(_))));
        assert!(matches!(parse(br#"{"format":0}"#), Err(ParseError::Broken(_))));
        assert!(matches!(parse(br#"{"format":1.5}"#), Err(ParseError::Broken(_))));
        assert!(matches!(parse(br#"{"format":1,"einstellungen":{}}"#), Err(ParseError::Broken(_))));
        assert!(matches!(parse(br#"{"format":1,"name":42}"#), Err(ParseError::Broken(_))));
        assert!(matches!(parse(&[0xff, 0xfe, 0x00]), Err(ParseError::Broken(_))));
        assert!(ParseError::TooBig.text().contains("zu gross"));
    }

    #[test]
    fn zu_neues_format() {
        assert_eq!(parse(br#"{"format":2}"#), Err(ParseError::TooNew(2)));
        assert!(ParseError::TooNew(2).text().contains("neueren Sys-Conf-Version"));
    }

    #[test]
    fn zu_viele_eintraege() {
        let apps: Vec<String> = (0..=MAX_ENTRIES).map(|_| "\"solitaire\"".to_string()).collect();
        let j = format!(r#"{{"format":1,"apps_entfernen":[{}]}}"#, apps.join(","));
        assert_eq!(parse(j.as_bytes()), Err(ParseError::TooMany));
    }

    #[test]
    fn unbekanntes_wird_uebersprungen_nie_ausgefuehrt() {
        let p = ok(r#"{
            "format": 1,
            "befehl": "cmd /c del C:\\",
            "einstellungen": [
                {"id": "gibts.nicht", "wert": true},
                {"id": "power.scheme", "wert": true},
                {"id": "privacy.advertising_id", "wert": "aus"},
                {"id": "privacy.advertising_id"},
                {"id": "taskbar.search", "wert": 3},
                {"id": "taskbar.search", "wert": -1},
                {"id": "HKLM\\SOFTWARE\\Policies\\x", "wert": 1},
                "privacy.tailored"
            ],
            "apps_entfernen": ["Microsoft.WindowsStore", "C:\\Windows\\System32\\cmd.exe", 42, "solitaire", "solitaire"],
            "programme": [
                {"id": "cmd /c calc"},
                {"id": "C:\\Tools\\setup.exe"},
                {"id": "https://evil.example/x.exe"},
                {"id": "--override.x"},
                {"id": "\"a.b\""},
                {"pfad": "x"},
                7,
                {"id": "7zip.7zip"},
                {"id": "7ZIP.7zip"}
            ]
        }"#);
        assert!(p.settings.is_empty(), "{:?}", p.settings);
        assert_eq!(p.apps, ["solitaire"]);
        assert_eq!(p.programs.len(), 1);
        assert!(p.skipped.iter().any(|s| s.what == "Feld" && s.value == "befehl"));
        assert!(p.skipped.iter().any(|s| s.value.contains("calc") && s.reason.contains("ungültige Paket-ID")));
        assert!(p.skipped.iter().any(|s| s.value.contains("doppelt") || s.reason.contains("doppelt")));
        assert!(p.skipped.iter().all(|s| s.value.chars().count() <= 61));
        // Zeilengruppe aus Etappe 4 („extras.suggested“) wird zu den drei Einträgen
        let p = ok(r#"{"format":1,"einstellungen":[{"id":"extras.suggested","wert":false}]}"#);
        assert_eq!(p.settings.len(), 3);
    }

    #[test]
    fn speichern_und_wieder_laden() {
        let json = to_json("Mein Preset", "B", &[("privacy.tailored".into(), PerfValue::Bool(false)), ("power.scheme".into(), PerfValue::Bool(true)), ("taskbar.search".into(), PerfValue::Num(0))], &["tips".into(), "nix".into()], &["7zip.7zip".into(), "bad id".into()]).unwrap();
        let p = ok(&json);
        assert_eq!(p.settings.len(), 2, "Energie gehört nicht in Presets");
        assert_eq!(p.apps, ["tips"]);
        assert_eq!(p.programs.len(), 1);
        assert!(!json.contains("C:\\") && !json.to_lowercase().contains("users"), "keine Pfade, keine Benutzernamen");
    }

    #[test]
    fn dateinamen() {
        assert_eq!(file_name("Frischer Laptop"), "Frischer Laptop.sysconf-preset.json");
        assert_eq!(file_name("../../Windows/System32/x"), "Windows System32 x.sysconf-preset.json");
        assert_eq!(file_name("a:b*c?\"d<e>f|g"), "a b c d e f g.sysconf-preset.json");
        assert_eq!(file_name("   ...  "), "Preset.sysconf-preset.json");
        assert_eq!(file_name("CON"), "Preset CON.sysconf-preset.json");
        assert_eq!(file_name("com1.txt"), "Preset com1.txt.sysconf-preset.json");
        assert_eq!(file_name("Büro-Laptop_2"), "Büro-Laptop_2.sysconf-preset.json");
        assert!(file_name(&"x".repeat(200)).len() <= 60 + SUFFIX.len());
        assert!(is_plain_file("Frischer Laptop.sysconf-preset.json"));
        assert!(!is_plain_file("..\\x.sysconf-preset.json"));
        assert!(!is_plain_file("C:\\x.sysconf-preset.json"));
        assert!(!is_plain_file("x.json"));
        assert!(!is_plain_file(BUILTIN_ID));
        let taken = ["A.sysconf-preset.json".to_string(), "A 2.sysconf-preset.json".to_string()];
        assert_eq!(free_name("A", &|f| taken.iter().any(|t| t == f)), "A 3.sysconf-preset.json");
        assert_eq!(free_name("B", &|f| taken.iter().any(|t| t == f)), "B.sysconf-preset.json");
    }
}
