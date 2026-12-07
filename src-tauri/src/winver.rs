//! Windows-Version zuverlässig erkennen.
//!
//! Warum `RtlGetVersion` und nicht `GetVersionEx`? GetVersionEx lügt je nach
//! Manifest: Ohne passenden Eintrag meldet es Windows 8 (6.2), egal was wirklich
//! läuft. RtlGetVersion (ntdll) liefert immer die echte Version und Build-Nummer.
//!
//! Dazu aus der Registry (HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion, nur lesen):
//! * `DisplayVersion` (z. B. "24H2", ab 20H2) bzw. `ReleaseId` bei älteren Versionen
//! * `EditionID` (z. B. "Professional" → "Pro")
//! * `UBR` (Update Build Revision, z. B. 2605 → Build 26100.2605)
//!
//! Achtung: `ProductName` steht auch unter Windows 11 auf "Windows 10 …" (bekannter
//! Fehler von Microsoft) – darum leiten wir den Namen aus der Build-Nummer ab:
//! Build ≥ 22000 = Windows 11.

use serde::Serialize;

/// Erster Build von Windows 11.
pub const WIN11_BUILD: u32 = 22000;
/// Windows 10 22H2 – ältester offiziell unterstützter Stand.
pub const WIN10_22H2_BUILD: u32 = 19045;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
    pub ubr: u32,
    pub display_version: String,
    pub edition: String,
    /// z. B. "Windows 11 Pro"
    pub name: String,
    pub is_win11: bool,
    /// Windows 10 22H2 (Build 19045) oder neuer
    pub supported: bool,
}

/// EditionID aus der Registry → kurzer Name, wie ihn Windows anzeigt.
pub fn edition_label(edition_id: &str) -> String {
    let label = match edition_id.trim() {
        "Core" | "CoreSingleLanguage" | "CoreCountrySpecific" | "CoreN" => "Home",
        "Professional" | "ProfessionalN" => "Pro",
        "ProfessionalWorkstation" | "ProfessionalWorkstationN" => "Pro for Workstations",
        "ProfessionalEducation" | "ProfessionalEducationN" => "Pro Education",
        // Windows 10/11 Enterprise multi-session meldet sich mit dieser EditionID
        "ServerRdsh" => "Enterprise multi-session",
        "Enterprise" | "EnterpriseN" => "Enterprise",
        "EnterpriseS" | "EnterpriseSN" => "Enterprise LTSC",
        "IoTEnterprise" => "IoT Enterprise",
        "IoTEnterpriseS" => "IoT Enterprise LTSC",
        "Education" | "EducationN" => "Education",
        other => other,
    };
    label.to_string()
}

/// Aus den Rohwerten die Anzeige bauen (reine Logik, getestet).
pub fn describe(major: u32, minor: u32, build: u32, ubr: u32, display_version: &str, edition_id: &str) -> WindowsVersion {
    let is_win11 = major == 10 && build >= WIN11_BUILD;
    let base = match (major, minor) {
        (10, _) if is_win11 => "Windows 11".to_string(),
        (10, _) => "Windows 10".to_string(),
        (6, 3) => "Windows 8.1".to_string(),
        (6, 2) => "Windows 8".to_string(),
        (6, 1) => "Windows 7".to_string(),
        _ => format!("Windows {major}.{minor}"),
    };
    let edition = edition_label(edition_id);
    let name = if edition.is_empty() { base } else { format!("{base} {edition}") };
    WindowsVersion {
        major,
        minor,
        build,
        ubr,
        display_version: display_version.trim().to_string(),
        edition,
        name,
        is_win11,
        supported: major == 10 && build >= WIN10_22H2_BUILD,
    }
}

#[cfg(windows)]
fn read() -> WindowsVersion {
    use crate::winreg::{read_dword, read_string, Root};
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;

    // SAFETY: OSVERSIONINFOW ist ein reines C-Struct; nullen ist gültig.
    // dwOSVersionInfoSize muss vor dem Aufruf gesetzt sein (so verlangt es die API).
    let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
    // SAFETY: `info` ist korrekt initialisiert und lebt bis nach dem Aufruf.
    let status = unsafe { RtlGetVersion(&mut info) };
    let (major, minor, build) = if status == 0 {
        (info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber)
    } else {
        (0, 0, 0)
    };

    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let text = |name: &str| read_string(Root::LocalMachine, KEY, name).ok().flatten().unwrap_or_default();
    let display = {
        let d = text("DisplayVersion");
        if d.is_empty() { text("ReleaseId") } else { d }
    };
    let ubr = read_dword(Root::LocalMachine, KEY, "UBR").ok().flatten().unwrap_or(0);
    describe(major, minor, build, ubr, &display, &text("EditionID"))
}

#[cfg(not(windows))]
fn read() -> WindowsVersion {
    // Entwicklung unter Linux: so tun, als liefe Windows 11 (wie der Mock im Browser)
    describe(10, 0, 26100, 0, "24H2", "Professional")
}

/// Windows-Version für das Frontend (Übersicht, „Nur Windows 11“-Baustein).
#[tauri::command]
pub fn get_windows_version() -> WindowsVersion {
    read()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_11_aus_build() {
        let v = describe(10, 0, 26100, 2605, "24H2", "Professional");
        assert!(v.is_win11);
        assert!(v.supported);
        assert_eq!(v.name, "Windows 11 Pro");
        assert_eq!(v.display_version, "24H2");
    }

    #[test]
    fn grenze_windows_11() {
        assert!(describe(10, 0, 22000, 0, "21H2", "Core").is_win11);
        assert!(!describe(10, 0, 21999, 0, "", "Core").is_win11);
        assert_eq!(describe(10, 0, 22000, 0, "21H2", "Core").name, "Windows 11 Home");
    }

    #[test]
    fn windows_10_22h2_unterstuetzt() {
        let v = describe(10, 0, 19045, 5131, "22H2", "Enterprise");
        assert!(!v.is_win11);
        assert!(v.supported);
        assert_eq!(v.name, "Windows 10 Enterprise");
    }

    #[test]
    fn aeltere_windows_10_nicht_unterstuetzt() {
        assert!(!describe(10, 0, 19044, 0, "21H2", "Professional").supported);
        assert!(!describe(10, 0, 17763, 0, "1809", "EnterpriseS").supported);
        assert!(!describe(6, 1, 7601, 0, "", "Professional").supported);
        assert_eq!(describe(6, 1, 7601, 0, "", "Professional").name, "Windows 7 Pro");
    }

    #[test]
    fn editionen() {
        assert_eq!(edition_label("Professional"), "Pro");
        assert_eq!(edition_label("CoreSingleLanguage"), "Home");
        assert_eq!(edition_label("EnterpriseS"), "Enterprise LTSC");
        assert_eq!(edition_label("Education"), "Education");
        assert_eq!(edition_label("EducationN"), "Education");
        assert_eq!(edition_label("ServerRdsh"), "Enterprise multi-session");
        assert_eq!(edition_label("ProfessionalEducationN"), "Pro Education");
        assert_eq!(edition_label("Unbekannt"), "Unbekannt", "Unbekanntes bleibt, wie es ist");
        assert_eq!(describe(10, 0, 26100, 0, "", "").name, "Windows 11", "ohne Edition nur der Name");
    }

    #[test]
    fn unbekannte_version() {
        let v = describe(0, 0, 0, 0, "", "");
        assert!(!v.is_win11);
        assert!(!v.supported);
        assert_eq!(v.name, "Windows 0.0");
    }
}
