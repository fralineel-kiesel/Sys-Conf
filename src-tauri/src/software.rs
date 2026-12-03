//! Modul Infos → Reiter „Software“: installierte Programme. Nur lesen.
//!
//! Quellen: die Uninstall-Schlüssel der Registry
//! * HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall (64 Bit, alle Benutzer)
//! * HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall (32 Bit, alle Benutzer)
//! * HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall (aktueller Benutzer)
//!
//! Microsoft-Store-Apps (MSIX/Appx) stehen dort nicht – bewusst nicht enthalten.
//! „Versteckt“ (Checkbox in der Ansicht): Systemkomponenten (`SystemComponent=1`),
//! Einträge mit `ParentKeyName` (Teil eines anderen Programms) und Windows-Updates (KB…).
//! Doppelte Einträge (gleicher Name + Version, z. B. 32 und 64 Bit) werden zusammengeführt.

use serde::Serialize;

/// Höchstzahl gelesener Einträge (Schutz vor kaputten Registrys).
const MAX_ENTRIES: usize = 20_000;

/// Ein Eintrag so, wie er in der Registry steht.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawEntry {
    pub name: Option<String>,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_date: Option<String>,
    pub system_component: bool,
    pub parent_key: Option<String>,
    pub release_type: Option<String>,
    /// true = HKCU (nur aktueller Benutzer)
    pub per_user: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    /// "YYYY-MM-DD"
    pub install_date: Option<String>,
    /// "machine" (alle Benutzer) | "user" (aktueller Benutzer)
    pub source: String,
    /// Systemkomponente, Teil eines anderen Programms oder Windows-Update
    pub hidden: bool,
}

/// "20240115" → "2024-01-15"; andere Formate (manche Installer schreiben Unsinn) → None.
pub fn parse_install_date(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() != 8 || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (y, m, d): (u32, u32, u32) = (s[0..4].parse().ok()?, s[4..6].parse().ok()?, s[6..8].parse().ok()?);
    ((1990..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Windows-Update/Hotfix? (KB-Nummer im Namen oder ReleaseType)
pub fn is_update(name: &str, release_type: Option<&str>) -> bool {
    if let Some(rt) = release_type {
        let rt = rt.trim().to_lowercase();
        if matches!(rt.as_str(), "update" | "hotfix" | "security update" | "servicepack" | "service pack") {
            return true;
        }
    }
    // "KB" + mindestens 6 Ziffern als eigenes Wort, z. B. "(KB5034441)"
    let b = name.as_bytes();
    (0..b.len().saturating_sub(7)).any(|i| {
        let starts_word = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        let digits = b[i + 2..].iter().take_while(|c| c.is_ascii_digit()).count();
        starts_word && b[i].eq_ignore_ascii_case(&b'k') && b[i + 1].eq_ignore_ascii_case(&b'b') && digits >= 6
    })
}

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(crate::val::clean).filter(|s| !s.is_empty())
}

/// Registry-Eintrag → Programm. Ohne DisplayName ist es kein Programm (None).
pub fn classify(e: &RawEntry) -> Option<Program> {
    let name = clean_opt(e.name.as_deref())?;
    let hidden = e.system_component || e.parent_key.as_deref().is_some_and(|p| !p.trim().is_empty()) || is_update(&name, e.release_type.as_deref());
    Some(Program {
        version: clean_opt(e.version.as_deref()),
        publisher: clean_opt(e.publisher.as_deref()),
        install_date: e.install_date.as_deref().and_then(parse_install_date),
        source: if e.per_user { "user" } else { "machine" }.into(),
        hidden,
        name,
    })
}

/// Doppelte zusammenführen: gleicher Name + gleiche Version (ohne Gross/Klein).
/// „Alle Benutzer“ gewinnt, fehlende Felder werden aus dem Duplikat ergänzt,
/// sichtbar gewinnt über versteckt. Ergebnis nach Name sortiert.
pub fn merge(list: Vec<Program>) -> Vec<Program> {
    let mut out: Vec<Program> = Vec::with_capacity(list.len());
    let mut index: std::collections::HashMap<(String, String), usize> = std::collections::HashMap::new();
    for p in list {
        let key = (p.name.to_lowercase(), p.version.clone().unwrap_or_default().to_lowercase());
        match index.get(&key) {
            Some(&i) => {
                let q = &mut out[i];
                if p.source == "machine" {
                    q.source = "machine".into();
                }
                q.publisher = q.publisher.take().or(p.publisher);
                q.install_date = q.install_date.take().or(p.install_date);
                q.hidden = q.hidden && p.hidden;
            }
            None => {
                index.insert(key, out.len());
                out.push(p);
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.version.cmp(&b.version)));
    out
}

#[tauri::command]
pub async fn info_software() -> Result<Vec<Program>, String> {
    crate::blocking(|| {
        let raw = imp::read_all();
        Ok(merge(raw.iter().filter_map(classify).collect()))
    })
    .await
}

#[cfg(windows)]
mod imp {
    use super::{RawEntry, MAX_ENTRIES};
    use crate::winreg::{RegKey, Root};

    const SOURCES: [(Root, &str, bool); 3] = [
        (Root::LocalMachine, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", false),
        (Root::LocalMachine, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", false),
        (Root::CurrentUser, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", true),
    ];

    pub fn read_all() -> Vec<RawEntry> {
        let mut out = Vec::new();
        for (root, path, per_user) in SOURCES {
            let Ok(key) = RegKey::open(root, path) else { continue };
            for name in key.subkeys() {
                if out.len() >= MAX_ENTRIES {
                    return out;
                }
                let Ok(sub) = key.sub(&name) else { continue };
                out.push(RawEntry {
                    name: sub.string("DisplayName"),
                    version: sub.string("DisplayVersion"),
                    publisher: sub.string("Publisher"),
                    install_date: sub.string("InstallDate"),
                    system_component: sub.number("SystemComponent") == Some(1),
                    parent_key: sub.string("ParentKeyName"),
                    release_type: sub.string("ReleaseType"),
                    per_user,
                });
            }
        }
        out
    }
}

#[cfg(not(windows))]
mod imp {
    use super::RawEntry;
    pub fn read_all() -> Vec<RawEntry> {
        let _ = super::MAX_ENTRIES;
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(name: &str, version: &str) -> RawEntry {
        RawEntry { name: Some(name.into()), version: Some(version.into()), ..Default::default() }
    }

    #[test]
    fn installationsdatum() {
        assert_eq!(parse_install_date("20240115").as_deref(), Some("2024-01-15"));
        assert_eq!(parse_install_date(" 20231231 ").as_deref(), Some("2023-12-31"));
        assert_eq!(parse_install_date("2024-01-15"), None);
        assert_eq!(parse_install_date("15.01.2024"), None);
        assert_eq!(parse_install_date("20241341"), None);
        assert_eq!(parse_install_date(""), None);
    }

    #[test]
    fn updates_erkennen() {
        assert!(is_update("Update für Windows 10 für x64-basierte Systeme (KB5001716)", None));
        assert!(is_update("Security Update for Microsoft Office (KB4011041) 64-Bit Edition", None));
        assert!(is_update("KB2468871", None));
        assert!(is_update("Irgendwas", Some("Hotfix")));
        assert!(is_update("Irgendwas", Some("Security Update")));
        assert!(!is_update("7-Zip 23.01 (x64)", None));
        assert!(!is_update("Notepad++ (64-bit x64)", None));
        assert!(!is_update("SKB12345678 Tool", None), "KB mitten im Wort zählt nicht");
        assert!(!is_update("KB12", None), "zu kurz");
    }

    #[test]
    fn filter_systemkomponenten() {
        assert_eq!(classify(&RawEntry::default()), None, "ohne Namen kein Programm");
        assert_eq!(classify(&raw("  ", "1")), None);
        let p = classify(&raw("7-Zip 23.01 (x64)", "23.01")).unwrap();
        assert!(!p.hidden);
        assert_eq!(p.source, "machine");
        assert!(classify(&RawEntry { system_component: true, ..raw("Microsoft Visual C++ 2022 X64 Minimum Runtime", "14.38") }).unwrap().hidden);
        assert!(classify(&RawEntry { parent_key: Some("OfficeClickToRun".into()), ..raw("Office 16 Click-to-Run Licensing Component", "16") }).unwrap().hidden);
        assert!(!classify(&RawEntry { parent_key: Some(" ".into()), ..raw("X", "1") }).unwrap().hidden, "leerer ParentKeyName zählt nicht");
        assert!(classify(&raw("Update für Microsoft Office 2016 (KB4484103) 64-Bit Edition", "")).unwrap().hidden);
        let u = classify(&RawEntry { per_user: true, install_date: Some("20240301".into()), ..raw("Zoom", "5.17") }).unwrap();
        assert_eq!(u.source, "user");
        assert_eq!(u.install_date.as_deref(), Some("2024-03-01"));
    }

    #[test]
    fn doppelte_zusammenfuehren() {
        let mut a = classify(&raw("Google Chrome", "120.0")).unwrap();
        a.publisher = None;
        let mut b = classify(&RawEntry { per_user: true, ..raw("google chrome", "120.0") }).unwrap();
        b.publisher = Some("Google LLC".into());
        let c = classify(&raw("Google Chrome", "119.0")).unwrap();
        let d = classify(&raw("7-Zip", "23.01")).unwrap();
        let merged = merge(vec![b, a, c, d]);
        assert_eq!(merged.len(), 3, "andere Version bleibt eigener Eintrag");
        assert_eq!(merged[0].name, "7-Zip", "sortiert nach Name");
        let chrome = merged.iter().find(|p| p.version.as_deref() == Some("120.0")).unwrap();
        assert_eq!(chrome.source, "machine", "alle Benutzer gewinnt");
        assert_eq!(chrome.publisher.as_deref(), Some("Google LLC"), "Feld aus Duplikat ergänzt");
        // sichtbar gewinnt über versteckt
        let h = Program { hidden: true, ..classify(&raw("X", "1")).unwrap() };
        let v = classify(&raw("X", "1")).unwrap();
        assert!(!merge(vec![h, v])[0].hidden);
    }
}
