//! Protokoll des Moduls Einrichten: Was hat Sys-Conf ausgeführt?
//!
//! * Datei `setup-log.json` im Datenordner (portabel `Sys-Conf-Daten`, sonst `%APPDATA%\Sys-Conf`),
//!   versioniertes Format, atomar geschrieben. Kaputt → `.bak` + leer, zu neu → nie überschrieben.
//! * Je Eintrag: Zeitpunkt, Schrittart, Anzeigename, ID, Ergebnis, kurzer Grund. **Keine**
//!   Befehlszeilen, keine Pfade (Grund wird bereinigt), keine Ausgabe von winget.
//! * Gebunden an Gerät **und** Windows-Benutzer (derselbe gekürzte Hash wie die Snapshots).
//!   Einträge eines anderen PCs (USB-Stick) werden **ausgeblendet** und nur gezählt – wie beim
//!   Verlauf von Leistung: Was auf einem anderen PC passiert ist, hilft hier nicht weiter und geht
//!   niemanden etwas an, der den Stick gerade benutzt.
//! * Höchstens `MAX_PER_OWNER` Einträge pro Gerät/Benutzer (die ältesten fallen weg).

use super::{RowResult, StepKind};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

pub const FORMAT: u32 = 1;
pub const FILE_NAME: &str = "setup-log.json";
pub const MAX_PER_OWNER: usize = 200;
pub const MAX_TOTAL: usize = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    /// Unix-Sekunden
    pub at: i64,
    pub owner: String,
    pub kind: StepKind,
    pub label: String,
    pub id: String,
    pub result: RowResult,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogFile {
    pub format: u32,
    pub entries: Vec<LogEntry>,
}

impl Default for LogFile {
    fn default() -> Self {
        LogFile { format: FORMAT, entries: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Loaded {
    Ok(LogFile),
    Missing,
    Corrupt,
    TooNew(u32),
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogInfo {
    /// eigene Einträge, neueste zuerst (ohne Besitzer-Hash)
    pub entries: Vec<LogView>,
    /// ausgeblendete Einträge anderer PCs/Benutzer
    pub hidden_foreign: usize,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogView {
    pub at: i64,
    pub kind: StepKind,
    pub label: String,
    pub id: String,
    pub result: RowResult,
    pub reason: String,
}

// ---------------------------------------------------------------------------
// Rein, getestet
// ---------------------------------------------------------------------------

/// Text fürs Protokoll: ohne Steuerzeichen, gekürzt, und alles, was wie ein Pfad oder eine
/// Befehlszeile aussieht, wird zu „[Pfad]“.
pub fn sanitize(s: &str, max: usize) -> String {
    let words: Vec<String> = s
        .split_whitespace()
        .map(|w| {
            let looks_like_path = w.contains('\\') || w.contains(":/") || w.contains("://") || (w.len() >= 2 && w.as_bytes()[1] == b':' && w.as_bytes()[0].is_ascii_alphabetic()) || w.starts_with('%') || w.starts_with('/') || w.starts_with("--");
            if looks_like_path {
                "[Pfad]".to_string()
            } else {
                w.chars().filter(|c| !c.is_control()).collect()
            }
        })
        .collect();
    let t = words.join(" ");
    if t.chars().count() > max {
        format!("{}…", t.chars().take(max.saturating_sub(1)).collect::<String>())
    } else {
        t
    }
}

pub fn valid(e: &LogEntry) -> bool {
    crate::perf::snapshot::is_owner_key(&e.owner) && e.label.chars().count() <= 200 && e.id.chars().count() <= 200 && e.reason.chars().count() <= 400
}

pub fn parse(text: &str) -> Loaded {
    #[derive(Deserialize)]
    struct Head {
        format: u32,
    }
    match serde_json::from_str::<Head>(text) {
        Ok(h) if h.format > FORMAT => return Loaded::TooNew(h.format),
        Ok(_) => {}
        Err(_) => return Loaded::Corrupt,
    }
    match serde_json::from_str::<LogFile>(text) {
        // Ungültige Einträge fallen still weg (z. B. von Hand verändert)
        Ok(mut f) => {
            f.entries.retain(valid);
            Loaded::Ok(f)
        }
        Err(_) => Loaded::Corrupt,
    }
}

/// Einträge anhängen, Grenzen einhalten (pro Besitzer, gesamt).
pub fn add(mut file: LogFile, new: Vec<LogEntry>) -> LogFile {
    file.format = FORMAT;
    file.entries.extend(new.into_iter().filter(valid));
    // pro Besitzer nur die neuesten
    let mut keep = vec![true; file.entries.len()];
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for i in (0..file.entries.len()).rev() {
        let n = seen.entry(file.entries[i].owner.clone()).or_insert(0);
        *n += 1;
        if *n > MAX_PER_OWNER {
            keep[i] = false;
        }
    }
    let mut it = keep.into_iter();
    file.entries.retain(|_| it.next().unwrap_or(false));
    if file.entries.len() > MAX_TOTAL {
        let cut = file.entries.len() - MAX_TOTAL;
        file.entries.drain(..cut);
    }
    file
}

pub fn info(file: &LogFile, owner: &str) -> LogInfo {
    let own: Vec<LogView> = file
        .entries
        .iter()
        .rev()
        .filter(|e| e.owner == owner)
        .map(|e| LogView { at: e.at, kind: e.kind, label: e.label.clone(), id: e.id.clone(), result: e.result, reason: e.reason.clone() })
        .collect();
    LogInfo { hidden_foreign: file.entries.iter().filter(|e| e.owner != owner).count(), entries: own, notice: None }
}

pub fn entry(owner: &str, at: i64, kind: StepKind, label: &str, id: &str, result: RowResult, reason: &str) -> LogEntry {
    LogEntry { at, owner: owner.into(), kind, label: sanitize(label, 120), id: sanitize(id, 140), result, reason: sanitize(reason, 300) }
}

// ---------------------------------------------------------------------------
// Datei (dünn)
// ---------------------------------------------------------------------------

static FILE_LOCK: Mutex<()> = Mutex::new(());

pub fn load(dir: &Path) -> Loaded {
    match std::fs::read_to_string(dir.join(FILE_NAME)) {
        Ok(t) if t.len() > 4 << 20 => Loaded::Corrupt,
        Ok(t) => parse(&t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::Missing,
        Err(_) => Loaded::Corrupt,
    }
}

/// Anhängen. Err wird nur gemeldet – ein fehlendes Protokoll verhindert nie eine Änderung,
/// die der Benutzer bestätigt hat (der Snapshot der Einstellungen ist davon unabhängig).
pub fn append(dir: &Path, entries: Vec<LogEntry>) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    let _g = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let file = match load(dir) {
        Loaded::Ok(f) => f,
        Loaded::Missing => LogFile::default(),
        Loaded::TooNew(v) => return Err(format!("Das Protokoll stammt von einer neueren Sys-Conf-Version (Format {v}) und wird nicht überschrieben.")),
        Loaded::Corrupt => {
            let _ = std::fs::rename(dir.join(FILE_NAME), dir.join(format!("{FILE_NAME}.bak")));
            LogFile::default()
        }
    };
    let json = serde_json::to_string_pretty(&add(file, entries)).map_err(|e| e.to_string())?;
    crate::report::write_atomic(&dir.join(FILE_NAME), json.as_bytes())
}

/// Protokoll dieses Geräts/Benutzers lesen.
pub fn read_info() -> LogInfo {
    let Some(owner) = crate::perf::snapshot::this_owner() else {
        return LogInfo { notice: Some("Gerät oder Benutzer lässt sich nicht erkennen – kein Protokoll.".into()), ..LogInfo::default() };
    };
    let Ok(dir) = crate::paths::data_dir() else {
        return LogInfo { notice: Some("Datenordner nicht verfügbar.".into()), ..LogInfo::default() };
    };
    match load(&dir) {
        Loaded::Ok(f) => info(&f, &owner),
        Loaded::Missing => LogInfo::default(),
        Loaded::Corrupt => LogInfo { notice: Some("Das Protokoll war beschädigt und wird beim nächsten Eintrag neu angelegt (alte Datei: .bak).".into()), ..LogInfo::default() },
        Loaded::TooNew(v) => LogInfo { notice: Some(format!("Das Protokoll stammt von einer neueren Sys-Conf-Version (Format {v}).")), ..LogInfo::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0123456789abcdef0123456789abcdef";
    const B: &str = "fedcba9876543210fedcba9876543210";

    fn e(owner: &str, at: i64) -> LogEntry {
        entry(owner, at, StepKind::AppEntfernen, "Microsoft News", "bing_news", RowResult::Done, "")
    }

    #[test]
    fn begrenzung_auf_200() {
        let mut f = LogFile::default();
        f = add(f, (0..150).map(|i| e(A, i)).collect());
        f = add(f, (150..260).map(|i| e(A, i)).collect());
        f = add(f, vec![e(B, 1)]);
        let own = info(&f, A);
        assert_eq!(own.entries.len(), MAX_PER_OWNER);
        assert_eq!(own.entries[0].at, 259, "neueste zuerst");
        assert_eq!(own.entries.last().unwrap().at, 60, "älteste fallen weg");
        assert_eq!(own.hidden_foreign, 1);
    }

    #[test]
    fn kaputte_und_zu_neue_datei() {
        assert_eq!(parse("{kaputt"), Loaded::Corrupt);
        assert_eq!(parse("[]"), Loaded::Corrupt);
        assert_eq!(parse(r#"{"format":9,"entries":[]}"#), Loaded::TooNew(9));
        assert!(matches!(parse(r#"{"format":1,"entries":[]}"#), Loaded::Ok(_)));
        // ungültiger Besitzer fällt weg, Rest bleibt
        let f = add(LogFile::default(), vec![e(A, 1)]);
        let mut j = serde_json::to_value(&f).unwrap();
        j["entries"].as_array_mut().unwrap().push(serde_json::json!({"at":2,"owner":"Muster","kind":"appEntfernen","label":"x","id":"x","result":"done","reason":""}));
        match parse(&j.to_string()) {
            Loaded::Ok(f) => assert_eq!(f.entries.len(), 1),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn geraetebindung() {
        let f = add(LogFile::default(), vec![e(A, 1), e(B, 2), e(B, 3)]);
        let i = info(&f, A);
        assert_eq!(i.entries.len(), 1);
        assert_eq!(i.hidden_foreign, 2, "fremde Einträge nur gezählt");
        let j = serde_json::to_string(&i).unwrap();
        assert!(!j.contains(A), "der Besitzer-Hash geht nicht ans Frontend");
    }

    #[test]
    fn keine_pfade_und_befehle() {
        let s = sanitize(r#"winget.exe failed: C:\Users\muster\AppData\Local\Temp\x.log --override "/S" %TEMP%\y https://x.example/a"#, 300);
        assert!(!s.contains("Users") && !s.contains("muster") && !s.contains("--override") && !s.contains("%TEMP%") && !s.contains("https"), "{s}");
        assert!(s.contains("[Pfad]"));
        assert_eq!(sanitize("Installiert.", 300), "Installiert.");
        assert_eq!(sanitize("a\u{7}b", 300), "ab");
        assert!(sanitize(&"x ".repeat(400), 50).chars().count() <= 50);
        let le = entry(A, 1, StepKind::ProgrammInstallieren, "7-Zip", "7zip.7zip", RowResult::Failed, r"Fehler in D:\x");
        assert_eq!(le.reason, "Fehler in [Pfad]");
        assert_eq!(le.id, "7zip.7zip", "winget-IDs bleiben lesbar");
    }
}
