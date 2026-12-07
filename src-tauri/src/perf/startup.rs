//! Karte „Autostart-Programme“: zeigt, was beim Anmelden startet, und schaltet Einträge aus/ein –
//! genau wie der Task-Manager, **ohne etwas zu löschen**.
//!
//! Quellen (nur lesen): `HKCU\…\Run`, `HKLM\…\Run`, `HKLM\SOFTWARE\WOW6432Node\…\Run`, Startordner
//! (`FOLDERID_Startup`, `FOLDERID_CommonStartup`). Run-Einträge, Verknüpfungen und Dateien werden nie
//! verändert oder gelöscht.
//!
//! Ein/Aus steht in `…\Explorer\StartupApproved\{Run, Run32, StartupFolder}` (HKCU bzw. HKLM).
//! Microsoft dokumentiert das Format nicht. Belegt aus mehreren unabhängigen Quellen, die
//! übereinstimmen (HiJackThis Fork `modMain.bas`, Harlan Carvey „Does Autostart really mean
//! autostart?“ 2022, Greenshot-Doku, weitere Open-Source-Werkzeuge):
//! * 12 Bytes: DWORD (little-endian) + FILETIME.
//! * Gesehene Werte des ersten DWORD: 0x02, 0x06 = an; 0x03, 0x07 = aus (Bit 0 = aus).
//! * Beim Ausschalten steht in den letzten 8 Bytes der Zeitpunkt (FILETIME), beim Einschalten
//!   schreibt der Task-Manager Nullen.
//! * Fehlt der Wert, gilt der Eintrag als eingeschaltet.
//! * Run → Run, WOW6432Node\Run → Run32 (HKLM), Startordner → StartupFolder; Wertname = Name des
//!   Run-Werts bzw. Dateiname mit Endung. Gemeinsamer Startordner → HKLM.
//!
//! Alles andere (andere Länge, unbekannter Statuswert) heisst „Zustand unklar“ → nicht anfassen.

use super::{Avail, Caps, Group, Kind, PerfValue, SettingState};
use serde::Serialize;

pub const MAX_ENTRIES: usize = 500;
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Hkcu,
    Hklm,
    Hklm32,
    UserFolder,
    CommonFolder,
}

impl Source {
    pub const ALL: [Source; 5] = [Source::Hkcu, Source::Hklm, Source::Hklm32, Source::UserFolder, Source::CommonFolder];

    pub fn key(self) -> &'static str {
        match self {
            Source::Hkcu => "hkcu",
            Source::Hklm => "hklm",
            Source::Hklm32 => "hklm32",
            Source::UserFolder => "ufolder",
            Source::CommonFolder => "cfolder",
        }
    }

    pub fn from_key(k: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|s| s.key() == k)
    }

    /// Gilt für alle Benutzer (HKLM)
    pub fn machine(self) -> bool {
        matches!(self, Source::Hklm | Source::Hklm32 | Source::CommonFolder)
    }

    /// Schalten braucht Adminrechte
    pub fn admin(self) -> bool {
        self.machine()
    }

    /// Pfad des StartupApproved-Schlüssels (im jeweiligen Hive)
    pub fn approved_path(self) -> String {
        let sub = match self {
            Source::Hkcu | Source::Hklm => "Run",
            Source::Hklm32 => "Run32",
            Source::UserFolder | Source::CommonFolder => "StartupFolder",
        };
        format!(r"{APPROVED}\{sub}")
    }

    /// Run-Schlüssel (nur lesen), None = Startordner
    pub fn run_path(self) -> Option<&'static str> {
        match self {
            Source::Hkcu | Source::Hklm => Some(r"Software\Microsoft\Windows\CurrentVersion\Run"),
            Source::Hklm32 => Some(r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Source::Hkcu => "Benutzer",
            Source::Hklm => "Alle Benutzer",
            Source::Hklm32 => "Alle Benutzer (32-Bit)",
            Source::UserFolder => "Startordner",
            Source::CommonFolder => "Startordner (alle Benutzer)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    /// Volle Befehlszeile (nur in der Ansicht als Tooltip – nie im Bericht)
    pub command: String,
    /// Programmpfad bzw. Datei im Startordner (ohne Argumente)
    pub path: String,
    pub publisher: Option<String>,
    pub source: Source,
    pub source_label: String,
    /// None = Zustand unklar
    pub enabled: Option<bool>,
    /// None = nicht geprüft (Netzpfad, nur Programmname)
    pub file_missing: Option<bool>,
    /// Grund, warum nur angezeigt wird (Windows-Komponente, Sys-Conf selbst)
    pub protected: Option<String>,
    /// Rohwert des StartupApproved-Werts (Raw/Unset)
    pub raw: PerfValue,
}

// ---------------------------------------------------------------------------
// StartupApproved-Wert (rein, getestet)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approved {
    /// kein Wert → eingeschaltet
    Missing,
    Known { enabled: bool, bytes: [u8; 12] },
    /// anderes Format → nicht anfassen
    Unknown,
}

/// Bekannte Statuswerte (erstes DWORD): 2/6 an, 3/7 aus.
const KNOWN_FLAGS: [u8; 4] = [0x02, 0x03, 0x06, 0x07];

pub fn decode(raw: Option<&[u8]>) -> Approved {
    let Some(b) = raw else { return Approved::Missing };
    if b.len() != 12 || !KNOWN_FLAGS.contains(&b[0]) || b[1..4] != [0, 0, 0] {
        return Approved::Unknown;
    }
    let mut bytes = [0u8; 12];
    bytes.copy_from_slice(b);
    Approved::Known { enabled: b[0] & 1 == 0, bytes }
}

/// Zielwert zum Ein-/Ausschalten. Nur das Statusbit und der Zeitstempel ändern sich, alle
/// anderen Bytes bleiben. None = Zustand unklar → nicht anfassen.
pub fn target(cur: &Approved, enable: bool, now_ft: u64) -> Option<PerfValue> {
    match cur {
        Approved::Missing if enable => Some(PerfValue::Unset),
        Approved::Missing => {
            let mut b = [0u8; 12];
            b[0] = 0x03;
            b[4..].copy_from_slice(&now_ft.to_le_bytes());
            Some(PerfValue::Raw(super::hex(&b)))
        }
        Approved::Known { enabled, bytes } if *enabled == enable => Some(PerfValue::Raw(super::hex(bytes))),
        Approved::Known { bytes, .. } => {
            let mut b = *bytes;
            if enable {
                b[0] &= !1;
                b[4..].fill(0);
            } else {
                b[0] |= 1;
                b[4..].copy_from_slice(&now_ft.to_le_bytes());
            }
            Some(PerfValue::Raw(super::hex(&b)))
        }
        Approved::Unknown => None,
    }
}

/// Aktueller Wert eines Eintrags als `Approved`.
pub fn approved_of(v: &PerfValue) -> Approved {
    match v {
        PerfValue::Unset => Approved::Missing,
        PerfValue::Raw(h) => super::unhex(h).map(|b| decode(Some(&b))).unwrap_or(Approved::Unknown),
        _ => Approved::Unknown,
    }
}

// ---------------------------------------------------------------------------
// IDs, geschützte Einträge, Programmpfad (rein, getestet)
// ---------------------------------------------------------------------------

pub fn entry_id(src: Source, name: &str) -> String {
    format!("startup:{}:{name}", src.key())
}

pub fn parse_id(id: &str) -> Option<(Source, &str)> {
    let rest = id.strip_prefix("startup:")?;
    let (k, name) = rest.split_once(':')?;
    (!name.is_empty()).then_some(())?;
    Some((Source::from_key(k)?, name))
}

/// Name des Autostarts von Sys-Conf selbst (desktop.rs, HKCU\…\Run).
pub const OWN_RUN_VALUE: &str = "Sys-Conf";

/// Feste, kleine Liste: nur Anzeige, nie schalten.
/// * `SecurityHealth` (HKLM\…\Run, Symbol von Windows-Sicherheit, SecurityHealthSystray.exe) –
///   Wertname belegt (Microsoft Q&A, Wiederherstellungsanleitung).
/// * Der eigene Eintrag von Sys-Conf wird nur in den Einstellungen geschaltet.
pub fn protected(src: Source, name: &str) -> Option<&'static str> {
    if src == Source::Hklm && name.eq_ignore_ascii_case("SecurityHealth") {
        return Some("Windows-Komponente (Windows-Sicherheit) – nicht ändern.");
    }
    if src == Source::Hkcu && name == OWN_RUN_VALUE {
        return Some("Autostart von Sys-Conf – wird in den Einstellungen geschaltet.");
    }
    None
}

/// Programmpfad aus einer Befehlszeile – ohne Argumente (die können Zugangsdaten enthalten).
pub fn program_path(cmd: &str) -> String {
    let c = cmd.trim();
    if let Some(rest) = c.strip_prefix('"') {
        return rest.split('"').next().unwrap_or("").trim().to_string();
    }
    // Ohne Anführungszeichen: bis einschliesslich „.exe“ (Pfade mit Leerzeichen), sonst erstes Wort
    let lower = c.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find(".exe") {
        let end = from + pos + 4;
        if end == c.len() || c[end..].starts_with(' ') || c[end..].starts_with('\t') {
            return c[..end].to_string();
        }
        from = end;
    }
    c.split_whitespace().next().unwrap_or("").to_string()
}

/// Anzeige, wenn ein rundll32-Eintrag keine eindeutige DLL hat.
pub const RUNDLL_UNKNOWN: &str = "unbekannt (über rundll32)";

/// Startet die Befehlszeile `rundll32.exe`? (Nur der Dateiname zählt, Gross/Klein egal.)
pub fn is_rundll32(program: &str) -> bool {
    let name = program.rsplit(['\\', '/']).next().unwrap_or("");
    name.eq_ignore_ascii_case("rundll32.exe") || name.eq_ignore_ascii_case("rundll32")
}

/// Bei `rundll32.exe <dll>,<Einsprung>`: die DLL, deren Hersteller angezeigt werden soll (rein, getestet).
///
/// Warum: Sonst zeigt die Autostart-Karte den Hersteller von rundll32.exe („Microsoft Corporation“)
/// statt den der eigentlichen DLL (z. B. Logitech Download Assistant).
///
/// * Das Argument wird **nur zum Auffinden** der DLL gelesen – nie angezeigt, gespeichert oder in
///   einen Bericht übernommen.
/// * Nur eindeutige Fälle: vollständiger Pfad (`C:\…\x.dll`, auch mit `%Umgebungsvariablen%`) oder
///   ein reiner Dateiname, der in System32 liegt (rundll32 liegt selbst dort, Windows sucht DLLs
///   zuerst im Ordner des Programms). Relative Pfade (`..\x.dll`, `sub\x.dll`) hängen vom
///   Arbeitsordner ab → None. Andere Endung als `.dll` → None.
/// * `expand` setzt Umgebungsvariablen ein, `exists` prüft, ob die Datei da ist (in Tests ersetzt).
pub fn rundll_dll(cmd: &str, expand: &dyn Fn(&str) -> String, system_dir: Option<&str>, exists: &dyn Fn(&str) -> bool) -> Option<String> {
    let c = cmd.trim();
    if !is_rundll32(&program_path(c)) {
        return None;
    }
    // Rest nach dem Programm (mit oder ohne Anführungszeichen)
    let rest = if let Some(r) = c.strip_prefix('"') {
        let end = r.find('"')?;
        &r[end + 1..]
    } else {
        let p = program_path(c);
        c.get(p.len()..)?
    };
    let rest = rest.trim_start();
    if rest.is_empty() {
        return None;
    }
    // Erstes Argument: in Anführungszeichen bis zum schliessenden, sonst bis Komma oder Leerzeichen
    let arg = if let Some(r) = rest.strip_prefix('"') {
        let end = r.find('"')?;
        &r[..end]
    } else {
        rest.split([',', ' ', '\t']).next().unwrap_or("")
    };
    // „datei.dll,Einsprung“ in Anführungszeichen kommt auch vor
    let arg = arg.split(',').next().unwrap_or("").trim();
    if arg.is_empty() || arg.len() > 260 || arg.chars().any(char::is_control) {
        return None;
    }
    let full = expand(arg);
    if full.contains('%') || !full.to_ascii_lowercase().ends_with(".dll") || full.contains('/') {
        return None; // Variable nicht auflösbar, andere Endung oder ungewöhnliche Schreibweise
    }
    let b = full.as_bytes();
    let absolute = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    let path = if absolute {
        if full.contains(r"\..\") || full.contains(r"\.\") {
            return None;
        }
        full
    } else if !full.contains('\\') && !full.contains(':') {
        // Reiner Dateiname → nur System32 (dort sucht rundll32 zuerst)
        format!(r"{}\{full}", system_dir?)
    } else {
        return None; // relativ oder UNC (Netzwerk wird nie geprüft)
    };
    exists(&path).then_some(path)
}

/// Zustand des Eintrags als `SettingState` (für Plan, Snapshot und Modus-unabhängige Logik).
pub fn state(e: &StartupEntry, caps: &Caps) -> SettingState {
    let approved = approved_of(&e.raw);
    let effective = match approved {
        Approved::Missing => Some(PerfValue::Bool(true)),
        Approved::Known { enabled, .. } => Some(PerfValue::Bool(enabled)),
        Approved::Unknown => None,
    };
    let (avail, why) = if approved == Approved::Unknown {
        (Avail::Readonly, "Zustand unklar (unbekanntes Format) – Sys-Conf fasst den Eintrag nicht an.".to_string())
    } else if let Some(p) = &e.protected {
        (Avail::Readonly, p.clone())
    } else if e.source.admin() && !caps.admin {
        (Avail::Admin, "Gilt für alle Benutzer – nur mit Adminrechten änderbar.".to_string())
    } else {
        (Avail::Ok, String::new())
    };
    SettingState {
        id: e.id.clone(),
        group: Group::Startup,
        label: e.name.clone(),
        help: e.path.clone(),
        kind: Kind::Toggle,
        value: Some(e.raw.clone()),
        effective,
        avail,
        why,
        admin: e.source.admin(),
        relogin: true,
        win11_only: false,
        unsettable: true,
        options: Vec::new(),
        ui_group: None,
    }
}

/// Sortierung: eingeschaltete zuerst, dann nach Name.
pub fn sort(entries: &mut [StartupEntry]) {
    entries.sort_by(|a, b| {
        let on = |e: &StartupEntry| e.enabled != Some(true);
        on(a).cmp(&on(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

pub struct Listing {
    pub entries: Vec<StartupEntry>,
    pub notes: Vec<String>,
}

fn make_entry(src: Source, name: String, command: String, path: String, publisher: Option<String>, file_missing: Option<bool>, raw: PerfValue) -> StartupEntry {
    let enabled = match approved_of(&raw) {
        Approved::Missing => Some(true),
        Approved::Known { enabled, .. } => Some(enabled),
        Approved::Unknown => None,
    };
    StartupEntry {
        id: entry_id(src, &name),
        protected: protected(src, &name).map(String::from),
        name,
        command,
        path,
        publisher,
        source: src,
        source_label: src.label().into(),
        enabled,
        file_missing,
        raw,
    }
}

// ---------------------------------------------------------------------------
// Windows: lesen und schalten
// ---------------------------------------------------------------------------

/// Alle Autostart-Einträge lesen (nur lesen).
pub fn list() -> Listing {
    let mut l = imp::list();
    l.entries.truncate(MAX_ENTRIES);
    sort(&mut l.entries);
    l
}

/// Aktueller StartupApproved-Wert eines Eintrags (Raw/Unset).
pub fn read_raw(src: Source, name: &str) -> Result<PerfValue, String> {
    imp::read_raw(src, name)
}

/// StartupApproved-Wert schreiben (Raw) oder löschen (Unset). Nur dieser Wert, nichts anderes.
pub fn write_raw(src: Source, name: &str, v: &PerfValue) -> Result<(), String> {
    match v {
        PerfValue::Raw(h) => {
            let bytes = super::unhex(h).ok_or("Ungültiger Wert.")?;
            if !matches!(decode(Some(&bytes)), Approved::Known { .. }) {
                return Err("Unbekanntes Format – wird nicht geschrieben.".into());
            }
            imp::write(src, name, Some(&bytes))
        }
        PerfValue::Unset => imp::write(src, name, None),
        _ => Err("Ungültiger Wert für einen Autostart-Eintrag.".into()),
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::winreg::{delete_value_if_any, read_binary_opt, set_binary, RegKey, Root};
    use crate::winutil::{from_wide, wide};

    fn root(src: Source) -> Root {
        if src.machine() {
            Root::LocalMachine
        } else {
            Root::CurrentUser
        }
    }

    pub fn read_raw(src: Source, name: &str) -> Result<PerfValue, String> {
        Ok(match read_binary_opt(root(src), &src.approved_path(), name)? {
            Some(b) => PerfValue::Raw(crate::perf::hex(&b)),
            None => PerfValue::Unset,
        })
    }

    pub fn write(src: Source, name: &str, bytes: Option<&[u8]>) -> Result<(), String> {
        let path = src.approved_path();
        match bytes {
            Some(b) => set_binary(root(src), &path, name, b),
            None => delete_value_if_any(root(src), &path, name),
        }
    }

    /// Netzpfad oder Netzlaufwerk? Dort wird nie etwas geprüft (kann minutenlang blockieren).
    fn is_remote_or_odd(path: &str) -> bool {
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        if path.starts_with(r"\\") {
            return true;
        }
        let b = path.as_bytes();
        if b.len() < 3 || b[1] != b':' {
            return true; // kein vollständiger Pfad
        }
        let root = wide(&format!("{}:\\", b[0] as char));
        // SAFETY: root ist nullterminiert. 2 = DRIVE_REMOVABLE, 3 = DRIVE_FIXED
        let t = unsafe { GetDriveTypeW(root.as_ptr()) };
        !(t == 2 || t == 3)
    }

    fn expand(s: &str) -> String {
        use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
        let src = wide(s);
        let mut buf = vec![0u16; 1024];
        // SAFETY: buf hat die angegebene Länge.
        let n = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if n == 0 || n > buf.len() {
            return s.to_string();
        }
        from_wide(&buf)
    }

    fn system_dir() -> Option<String> {
        use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
        let mut buf = [0u16; 260];
        // SAFETY: buf hat die angegebene Länge.
        let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        (n > 0 && n < buf.len()).then(|| String::from_utf16_lossy(&buf[..n]))
    }

    /// Programmpfad vollständig machen und prüfen. (Pfad, fehlt?)
    fn resolve(cmd: &str) -> (String, Option<bool>) {
        let p = expand(&program_path(cmd));
        if p.is_empty() {
            return (p, None);
        }
        let full = if p.contains('\\') {
            p.clone()
        } else {
            match system_dir() {
                Some(d) if std::path::Path::new(&format!(r"{d}\{p}")).exists() => format!(r"{d}\{p}"),
                _ => return (p, None), // nur ein Programmname: nicht sicher prüfbar
            }
        };
        if is_remote_or_odd(&full) {
            return (full, None);
        }
        let exists = std::path::Path::new(&full).is_file();
        (full, Some(!exists))
    }

    /// Hersteller aus den Versionsinformationen der Datei (CompanyName).
    fn publisher(path: &str) -> Option<String> {
        use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
        if is_remote_or_odd(path) {
            return None;
        }
        let p = wide(path);
        let mut handle = 0u32;
        // SAFETY: p nullterminiert.
        let size = unsafe { GetFileVersionInfoSizeW(p.as_ptr(), &mut handle) };
        if size == 0 || size > 4 << 20 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        // SAFETY: data hat `size` Bytes.
        if unsafe { GetFileVersionInfoW(p.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
            return None;
        }
        let query = |sub: &str| -> Option<Vec<u16>> {
            let s = wide(sub);
            let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut len = 0u32;
            // SAFETY: data ist ein gültiger Versionsblock; ptr zeigt danach in data hinein.
            let ok = unsafe { VerQueryValueW(data.as_ptr().cast(), s.as_ptr(), &mut ptr, &mut len) };
            if ok == 0 || ptr.is_null() || len == 0 {
                return None;
            }
            // Für Texte ist len in Zeichen, für \VarFileInfo in Bytes – höchstens so viel lesen,
            // wie data überhaupt hat (ptr zeigt in data hinein).
            let start = data.as_ptr() as usize;
            let at = ptr as usize;
            if at < start || at >= start + data.len() {
                return None;
            }
            let max = ((start + data.len() - at) / 2).min(len as usize);
            // SAFETY: ptr liegt in data und hat mindestens `max` u16 (durch len und data begrenzt).
            Some(unsafe { std::slice::from_raw_parts(ptr as *const u16, max) }.to_vec())
        };
        let mut langs: Vec<String> = Vec::new();
        if let Some(t) = query(r"\VarFileInfo\Translation") {
            // Paare (Sprache, Codepage) als u16; len war in Bytes → nur ganze Paare
            for pair in t.chunks_exact(2).take(4) {
                langs.push(format!("{:04x}{:04x}", pair[0], pair[1]));
            }
        }
        langs.extend(["040904b0".to_string(), "040904e4".to_string(), "000004b0".to_string()]);
        for l in langs {
            if let Some(v) = query(&format!(r"\StringFileInfo\{l}\CompanyName")) {
                let s = from_wide(&v).trim().to_string();
                if !s.is_empty() {
                    return Some(s.chars().take(120).collect());
                }
            }
        }
        None
    }

    fn known_folder(id: &windows_sys::core::GUID) -> Option<String> {
        use windows_sys::Win32::System::Com::CoTaskMemFree;
        use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
        let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
        // SAFETY: p wird von der Funktion gesetzt und unten mit CoTaskMemFree freigegeben.
        let hr = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p) };
        // SAFETY: p ist null oder ein gültiger String der Shell.
        let s = unsafe { crate::winutil::from_wide_ptr(p) };
        // SAFETY: auch bei Fehler muss p freigegeben werden (laut Doku).
        unsafe { CoTaskMemFree(p as *const core::ffi::c_void) };
        (hr >= 0 && !s.is_empty()).then_some(s)
    }

    fn approved(src: Source, name: &str) -> PerfValue {
        // nicht lesbar → wie „unklar“ behandeln (Raw ohne gültiges Format)
        read_raw(src, name).unwrap_or_else(|_| PerfValue::Raw(String::new()))
    }

    pub fn list() -> Listing {
        use windows_sys::Win32::UI::Shell::{FOLDERID_CommonStartup, FOLDERID_Startup};
        let mut entries = Vec::new();
        let mut notes = Vec::new();
        for src in [Source::Hkcu, Source::Hklm, Source::Hklm32] {
            let Some(path) = src.run_path() else { continue };
            let key = match RegKey::open_opt(root(src), path) {
                Ok(Some(k)) => k,
                Ok(None) => continue,
                Err(e) => {
                    notes.push(format!("{}: {e}", src.label()));
                    continue;
                }
            };
            for name in key.value_names() {
                if name.is_empty() || entries.len() >= MAX_ENTRIES {
                    continue;
                }
                let Some(cmd) = key.string(&name) else { continue };
                let (full, missing) = resolve(&cmd);
                let publ = if missing != Some(false) {
                    None
                } else if is_rundll32(&full) {
                    // Hersteller der DLL, nicht von rundll32.exe; Argument wird sonst nirgends verwendet
                    let sys = system_dir();
                    let dll = rundll_dll(&cmd, &expand, sys.as_deref(), &|p| !is_remote_or_odd(p) && std::path::Path::new(p).is_file());
                    Some(dll.and_then(|d| publisher(&d)).unwrap_or_else(|| RUNDLL_UNKNOWN.to_string()))
                } else {
                    publisher(&full)
                };
                let raw = approved(src, &name);
                entries.push(make_entry(src, name, cmd, full, publ, missing, raw));
            }
        }
        for (src, id) in [(Source::UserFolder, &FOLDERID_Startup), (Source::CommonFolder, &FOLDERID_CommonStartup)] {
            let Some(dir) = known_folder(id) else { continue };
            if is_remote_or_odd(&dir) {
                notes.push(format!("{} liegt im Netz – Sys-Conf liest ihn nicht.", src.label()));
                continue;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for item in rd.flatten().take(MAX_ENTRIES) {
                let Ok(ft) = item.file_type() else { continue };
                let name = item.file_name().to_string_lossy().to_string();
                if !ft.is_file() || name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let full = format!(r"{dir}\{name}");
                let publ = if name.to_ascii_lowercase().ends_with(".exe") { publisher(&full) } else { None };
                let raw = approved(src, &name);
                entries.push(make_entry(src, name, full.clone(), full, publ, Some(false), raw));
            }
        }
        Listing { entries, notes }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn list() -> Listing {
        Listing { entries: Vec::new(), notes: Vec::new() }
    }
    pub fn read_raw(_src: Source, _name: &str) -> Result<PerfValue, String> {
        Err("Nur unter Windows verfügbar.".into())
    }
    pub fn write(_src: Source, _name: &str, _bytes: Option<&[u8]>) -> Result<(), String> {
        Err("Nur unter Windows verfügbar.".into())
    }
    // Hilfsfunktion nur unter Windows benutzt – hier für die Tests erreichbar halten
    #[allow(dead_code)]
    pub fn entry(src: Source, name: &str, raw: PerfValue) -> StartupEntry {
        make_entry(src, name.into(), String::new(), String::new(), None, None, raw)
    }
}

#[cfg(test)]
pub(crate) fn test_entry(src: Source, name: &str, raw: PerfValue) -> StartupEntry {
    make_entry(src, name.into(), format!("\"C:\\Programme\\{name}.exe\" --start --token=geheim"), format!("C:\\Programme\\{name}.exe"), None, Some(false), raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf::{hex, unhex};

    const TS: u64 = 0x01db_4a2b_1234_5678;

    #[test]
    fn dekodieren() {
        assert_eq!(decode(None), Approved::Missing);
        let on = [2u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(matches!(decode(Some(&on)), Approved::Known { enabled: true, .. }));
        let mut six = on;
        six[0] = 6;
        assert!(matches!(decode(Some(&six)), Approved::Known { enabled: true, .. }));
        let mut off = on;
        off[0] = 3;
        off[4..].copy_from_slice(&TS.to_le_bytes());
        assert!(matches!(decode(Some(&off)), Approved::Known { enabled: false, .. }));
        let mut seven = off;
        seven[0] = 7;
        assert!(matches!(decode(Some(&seven)), Approved::Known { enabled: false, .. }));
        // unbekannt/zu kurz/zu lang → nicht anfassen
        assert_eq!(decode(Some(&on[..11])), Approved::Unknown, "zu kurz");
        assert_eq!(decode(Some(&[2u8; 13])), Approved::Unknown, "zu lang");
        assert_eq!(decode(Some(&[])), Approved::Unknown);
        let mut odd = on;
        odd[0] = 0x05;
        assert_eq!(decode(Some(&odd)), Approved::Unknown, "unbekannter Statuswert");
        let mut high = on;
        high[2] = 1;
        assert_eq!(decode(Some(&high)), Approved::Unknown, "obere Bytes des DWORD nicht null");
    }

    #[test]
    fn ausschalten_einschalten() {
        // fehlt + aus → 03 00 00 00 + Zeit
        let off = target(&Approved::Missing, false, TS).unwrap();
        let PerfValue::Raw(h) = &off else { panic!() };
        let b = unhex(h).unwrap();
        assert_eq!(b[..4], [3, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(b[4..].try_into().unwrap()), TS);
        // fehlt + an → bleibt fehlend (schon an)
        assert_eq!(target(&Approved::Missing, true, TS), Some(PerfValue::Unset));
        // 06 (an) + aus → 07, Zeit gesetzt, sonst nichts
        let six = [6u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let v = target(&decode(Some(&six)), false, TS).unwrap();
        let b = unhex(match &v {
            PerfValue::Raw(h) => h,
            _ => panic!(),
        })
        .unwrap();
        assert_eq!(b[0], 7, "nur das Statusbit");
        assert_eq!(&b[1..4], &[0, 0, 0]);
        // 07 + an → 06 mit Nullen (wie Task-Manager)
        let back = target(&decode(Some(&b)), true, TS).unwrap();
        assert_eq!(back, PerfValue::Raw(hex(&six)));
        // schon im gewünschten Zustand → unverändert (gleiche Bytes)
        assert_eq!(target(&decode(Some(&six)), true, TS), Some(PerfValue::Raw(hex(&six))));
        // unklar → None
        assert_eq!(target(&Approved::Unknown, false, TS), None);
        assert_eq!(target(&Approved::Unknown, true, TS), None);
    }

    #[test]
    fn schreiben_nur_bekanntes_format() {
        assert!(write_raw(Source::Hkcu, "x", &PerfValue::Raw("0500000000000000000000000000".into())).is_err());
        assert!(write_raw(Source::Hkcu, "x", &PerfValue::Bool(true)).is_err());
    }

    #[test]
    fn ids() {
        let id = entry_id(Source::Hklm32, "Adobe: Updater");
        assert_eq!(parse_id(&id), Some((Source::Hklm32, "Adobe: Updater")), "Doppelpunkt im Namen bleibt");
        assert_eq!(parse_id("startup:xx:a"), None);
        assert_eq!(parse_id("startup:hkcu:"), None);
        assert_eq!(parse_id("power.scheme"), None);
    }

    #[test]
    fn geschuetzte_eintraege() {
        assert!(protected(Source::Hklm, "SecurityHealth").is_some());
        assert!(protected(Source::Hklm, "securityhealth").is_some());
        assert!(protected(Source::Hkcu, "SecurityHealth").is_none(), "nur der HKLM-Eintrag von Windows");
        assert!(protected(Source::Hkcu, OWN_RUN_VALUE).is_some());
        assert!(protected(Source::Hkcu, "OneDrive").is_none());
        let caps = Caps { admin: true, ..Caps::default() };
        let s = state(&test_entry(Source::Hklm, "SecurityHealth", PerfValue::Unset), &caps);
        assert_eq!(s.avail, Avail::Readonly);
    }

    #[test]
    fn zustand_und_adminpflicht() {
        let user = Caps::default();
        let s = state(&test_entry(Source::Hklm, "Teams", PerfValue::Unset), &user);
        assert_eq!(s.avail, Avail::Admin);
        assert_eq!(s.effective, Some(PerfValue::Bool(true)));
        let s = state(&test_entry(Source::Hkcu, "Teams", PerfValue::Raw("030000000000000000000000".into())), &user);
        assert_eq!(s.avail, Avail::Ok);
        assert_eq!(s.effective, Some(PerfValue::Bool(false)));
        let s = state(&test_entry(Source::Hkcu, "Kaputt", PerfValue::Raw("0300".into())), &user);
        assert_eq!(s.avail, Avail::Readonly, "unklar = nicht anfassen");
        assert_eq!(s.effective, None);
    }

    #[test]
    fn programmpfad_ohne_argumente() {
        assert_eq!(program_path(r#""C:\Program Files\App\app.exe" --minimized --token=abc"#), r"C:\Program Files\App\app.exe");
        assert_eq!(program_path(r"C:\Program Files\App\app.exe /background"), r"C:\Program Files\App\app.exe");
        assert_eq!(program_path(r"C:\Tools\x.exe"), r"C:\Tools\x.exe");
        assert_eq!(program_path(r"%windir%\system32\SecurityHealthSystray.exe"), r"%windir%\system32\SecurityHealthSystray.exe");
        assert_eq!(program_path(r"rundll32.exe C:\x.dll,Start"), "rundll32.exe");
        assert_eq!(program_path(r"C:\a.exed\b.exe -x"), r"C:\a.exed\b.exe", "„.exe“ mitten im Namen zählt nicht");
        assert_eq!(program_path("ctfmon"), "ctfmon");
        assert_eq!(program_path("   "), "");
        assert_eq!(program_path(r#""C:\nie geschlossen.exe"#), r"C:\nie geschlossen.exe");
    }

    fn env(s: &str) -> String {
        s.replace("%SystemRoot%", r"C:\Windows").replace("%windir%", r"C:\Windows").replace("%ProgramFiles%", r"C:\Program Files")
    }

    fn dll(cmd: &str, files: &[&str]) -> Option<String> {
        let ex = |p: &str| files.iter().any(|f| f.eq_ignore_ascii_case(p));
        rundll_dll(cmd, &env, Some(r"C:\Windows\System32"), &ex)
    }

    #[test]
    fn rundll32_hersteller_der_dll() {
        let lda = r"C:\Windows\System32\LogiLDA.dll";
        // Logitech Download Assistant: ohne Anführungszeichen
        assert_eq!(dll(r"C:\Windows\system32\rundll32.exe C:\Windows\System32\LogiLDA.dll,LogiFetch", &[lda]).as_deref(), Some(lda));
        // mit Anführungszeichen ums Programm und um die DLL
        assert_eq!(dll(r#""C:\Windows\System32\rundll32.exe" "C:\Program Files\Hersteller\x y.dll",Start /flag"#, &[r"C:\Program Files\Hersteller\x y.dll"]).as_deref(), Some(r"C:\Program Files\Hersteller\x y.dll"));
        // DLL und Einsprung zusammen in Anführungszeichen
        assert_eq!(dll(r#"rundll32.exe "C:\Tools\a.dll,Run""#, &[r"C:\Tools\a.dll"]).as_deref(), Some(r"C:\Tools\a.dll"));
        // Umgebungsvariablen
        assert_eq!(dll(r"%SystemRoot%\System32\rundll32.exe %ProgramFiles%\App\app.dll,Go", &[r"C:\Program Files\App\app.dll"]).as_deref(), Some(r"C:\Program Files\App\app.dll"));
        // nicht auflösbare Variable
        assert_eq!(dll(r"rundll32.exe %UNBEKANNT%\a.dll,Go", &[]), None);
        // reiner Dateiname → System32
        assert_eq!(dll("rundll32.exe LogiLDA.dll,LogiFetch", &[lda]).as_deref(), Some(lda));
        assert_eq!(dll("RUNDLL32 LogiLDA.dll,LogiFetch", &[lda]).as_deref(), Some(lda), "ohne .exe, Grossbuchstaben");
        // relative Pfade: hängen vom Arbeitsordner ab
        assert_eq!(dll(r"rundll32.exe ..\x.dll,Go", &[]), None);
        assert_eq!(dll(r"rundll32.exe sub\x.dll,Go", &[r"C:\Windows\System32\sub\x.dll"]), None);
        assert_eq!(dll(r"rundll32.exe C:\a\..\b.dll,Go", &[r"C:\a\..\b.dll"]), None);
        // Netzwerkpfad: nie
        assert_eq!(dll(r"rundll32.exe \\server\share\x.dll,Go", &[r"\\server\share\x.dll"]), None);
        // DLL fehlt
        assert_eq!(dll(r"rundll32.exe C:\weg\x.dll,Go", &[]), None);
        // kein Argument
        assert_eq!(dll("rundll32.exe", &[]), None);
        assert_eq!(dll(r#""C:\Windows\System32\rundll32.exe"   "#, &[]), None);
        // andere Endung / kein rundll32
        assert_eq!(dll(r"rundll32.exe shell32.cpl,Control_RunDLL", &[r"C:\Windows\System32\shell32.cpl"]), None);
        assert_eq!(dll(r"C:\Tools\x.exe C:\a.dll,Go", &[r"C:\a.dll"]), None);
        // offene Anführungszeichen
        assert_eq!(dll(r#"rundll32.exe "C:\a.dll,Go"#, &[r"C:\a.dll"]), None);
        assert!(is_rundll32(r"C:\WINDOWS\System32\RunDll32.exe"));
        assert!(!is_rundll32(r"C:\x\notrundll32.exe"));
    }

    #[test]
    fn sortierung() {
        let mut v = vec![
            test_entry(Source::Hkcu, "b", PerfValue::Raw("030000000000000000000000".into())),
            test_entry(Source::Hkcu, "Z", PerfValue::Unset),
            test_entry(Source::Hkcu, "a", PerfValue::Unset),
        ];
        sort(&mut v);
        let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a", "Z", "b"], "eingeschaltete zuerst, dann Name");
    }
}
