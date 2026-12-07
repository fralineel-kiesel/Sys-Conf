//! Bereich „Apps entfernen“ – vorinstallierte Store-/Inbox-Apps von einer **festen Liste**.
//!
//! Regeln (CLAUDE.md, Regeln 12 und 13):
//! * Das Frontend schickt nur die ID aus `APPS`. Die Zuordnung ID → Paketname (`Package.Id.Name`,
//!   nie der Versionsstring) und die Auflösung zum installierten Paket passieren hier.
//!   Es gibt **keinen** Befehl „entferne Paket mit Name X“.
//! * Die Negativliste `NEVER` wird **immer** geprüft – auch bei gültiger ID und noch einmal direkt
//!   vor dem Entfernen. Frameworks und Systempakete (`IsFramework`, `SignatureKind = System`)
//!   werden nie angefasst.
//! * Native API (`Windows.Management.Deployment.PackageManager`), kein PowerShell.
//!   „Nur für mein Konto“: `RemovePackageAsync`. „Für alle Konten“ (nur mit Adminrechten):
//!   `RemovePackageAsync(…, RemoveForAllUsers)` (ab Windows 10 2004) und danach
//!   `DeprovisionPackageForAllUsersAsync` (ab 1809, laut Doku nur mit Adminrechten).
//! * Quellen der Paketnamen und Belegstufen: `docs/einrichten-quellen.md`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Win {
    Both,
    W10,
    W11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    /// Spiele und Unterhaltung
    Games,
    /// Microsoft-Dienste
    Services,
    /// Büro und Kommunikation
    Office,
    /// Sonstige
    Other,
}

pub struct App {
    pub id: &'static str,
    pub label: &'static str,
    pub publisher: &'static str,
    pub summary: &'static str,
    pub win: Win,
    pub category: Category,
    /// Für „Alle Empfehlungen ankreuzen“ (unkritisch)
    pub recommended: bool,
    /// Hinweis in der Zeile (z. B. Xbox: Anmeldung in Spielen)
    pub note: Option<&'static str>,
    /// Paketnamen (`Package.Id.Name`), Gross/Klein egal
    pub packages: &'static [&'static str],
}

const MS: &str = "Microsoft";
const XBOX_NOTE: &str = "Kann die Anmeldung in Spielen betreffen.";

/// Die feste Liste. Nicht installierte Einträge zeigt die Seite nicht.
pub const APPS: &[App] = &[
    App { id: "solitaire", label: "Microsoft Solitaire Collection", publisher: MS, summary: "Kartenspiele mit Werbung.", win: Win::Both, category: Category::Games, recommended: true, note: None, packages: &["Microsoft.MicrosoftSolitaireCollection"] },
    App { id: "xbox", label: "Xbox-App", publisher: MS, summary: "Spiele-Store und Xbox-Konto.", win: Win::Both, category: Category::Games, recommended: false, note: Some(XBOX_NOTE), packages: &["Microsoft.GamingApp", "Microsoft.XboxApp"] },
    App { id: "xbox_gamebar", label: "Xbox Game Bar", publisher: MS, summary: "Einblendung für Aufnahmen und Chats in Spielen.", win: Win::Both, category: Category::Games, recommended: false, note: Some(XBOX_NOTE), packages: &["Microsoft.XboxGamingOverlay", "Microsoft.XboxGameOverlay"] },
    App { id: "movies_tv", label: "Filme & TV", publisher: MS, summary: "Videos abspielen und Filme kaufen.", win: Win::Both, category: Category::Games, recommended: false, note: None, packages: &["Microsoft.ZuneVideo"] },
    App { id: "bing_news", label: "Microsoft News", publisher: MS, summary: "Nachrichten von MSN.", win: Win::Both, category: Category::Services, recommended: true, note: None, packages: &["Microsoft.BingNews"] },
    App { id: "bing_weather", label: "Microsoft Wetter", publisher: MS, summary: "Wetter von MSN.", win: Win::Both, category: Category::Services, recommended: true, note: None, packages: &["Microsoft.BingWeather"] },
    App { id: "tips", label: "Tipps", publisher: MS, summary: "Einführung und Tipps zu Windows.", win: Win::Both, category: Category::Services, recommended: true, note: None, packages: &["Microsoft.Getstarted"] },
    App { id: "feedback_hub", label: "Feedback-Hub", publisher: MS, summary: "Rückmeldungen an Microsoft senden.", win: Win::Both, category: Category::Services, recommended: true, note: None, packages: &["Microsoft.WindowsFeedbackHub"] },
    App { id: "copilot", label: "Microsoft Copilot", publisher: MS, summary: "KI-Assistent von Microsoft.", win: Win::W11, category: Category::Services, recommended: false, note: Some("Windows lehnt das Entfernen je nach Version ab – Sys-Conf sagt es dann ehrlich."), packages: &["Microsoft.Copilot"] },
    App { id: "maps", label: "Karten", publisher: MS, summary: "Karten und Routen.", win: Win::Both, category: Category::Services, recommended: false, note: None, packages: &["Microsoft.WindowsMaps"] },
    App { id: "cortana", label: "Cortana (App)", publisher: MS, summary: "Sprachassistent (die Suche bleibt).", win: Win::W10, category: Category::Services, recommended: false, note: None, packages: &["Microsoft.549981C3F5F10"] },
    App { id: "mixed_reality", label: "Mixed Reality-Portal", publisher: MS, summary: "Einrichtung von VR-Brillen.", win: Win::W10, category: Category::Other, recommended: false, note: None, packages: &["Microsoft.MixedReality.Portal"] },
    App { id: "viewer_3d", label: "3D-Viewer", publisher: MS, summary: "3D-Modelle ansehen.", win: Win::W10, category: Category::Other, recommended: false, note: None, packages: &["Microsoft.Microsoft3DViewer"] },
    App { id: "clipchamp", label: "Clipchamp", publisher: MS, summary: "Videobearbeitung (Online-Konto nötig).", win: Win::W11, category: Category::Office, recommended: true, note: None, packages: &["Clipchamp.Clipchamp"] },
    App { id: "teams_personal", label: "Microsoft Teams (privat)", publisher: MS, summary: "Teams für private Konten (das alte „Chat“ von Windows 11).", win: Win::W11, category: Category::Office, recommended: true, note: Some("Nur das private Teams – das Teams für Arbeit oder Schule bleibt."), packages: &["MicrosoftTeams"] },
    App { id: "office_hub", label: "Microsoft 365 (Office)", publisher: MS, summary: "Startseite für Office-Apps; installiertes Office bleibt.", win: Win::Both, category: Category::Office, recommended: false, note: None, packages: &["Microsoft.MicrosoftOfficeHub"] },
    App { id: "todo", label: "Microsoft To Do", publisher: MS, summary: "Aufgabenlisten mit Microsoft-Konto.", win: Win::Both, category: Category::Office, recommended: false, note: None, packages: &["Microsoft.Todos"] },
    App { id: "phone_link", label: "Smartphone-Link", publisher: MS, summary: "Handy mit dem PC verbinden.", win: Win::Both, category: Category::Office, recommended: false, note: None, packages: &["Microsoft.YourPhone"] },
    App { id: "power_automate", label: "Power Automate", publisher: MS, summary: "Abläufe am PC automatisieren.", win: Win::W11, category: Category::Office, recommended: true, note: None, packages: &["Microsoft.PowerAutomateDesktop"] },
    App { id: "skype", label: "Skype", publisher: MS, summary: "Videotelefonie (eingestellt).", win: Win::W10, category: Category::Office, recommended: false, note: None, packages: &["Microsoft.SkypeApp"] },
    App { id: "quick_assist", label: "Remotehilfe (Quick Assist)", publisher: MS, summary: "Fernhilfe über das Internet.", win: Win::Both, category: Category::Other, recommended: false, note: Some("Wird von manchen Supportstellen für Fernhilfe genutzt."), packages: &["MicrosoftCorporationII.QuickAssist"] },
];

pub fn app(id: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.id == id)
}

// ---------------------------------------------------------------------------
// Negativliste (Regel 13) – hartcodiert, wird immer geprüft
// ---------------------------------------------------------------------------

/// Genaue Paketnamen, die Sys-Conf nie entfernt.
const NEVER_EXACT: &[&str] = &[
    "Microsoft.WindowsStore",
    "Microsoft.StorePurchaseApp",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.SecHealthUI",
    "Microsoft.Windows.SecHealthUI",
    "Microsoft.Windows.ShellExperienceHost",
    "Microsoft.Windows.StartMenuExperienceHost",
    "Microsoft.Windows.Search",
    "Microsoft.Windows.Cortana",
    "Microsoft.WindowsTerminal",
    "windows.immersivecontrolpanel",
    "Microsoft.Services.Store.Engagement",
    "Microsoft.AAD.BrokerPlugin",
    "Microsoft.AccountsControl",
    "Microsoft.Windows.CloudExperienceHost",
    "Microsoft.LockApp",
];

/// Präfixe: Frameworks, Laufzeiten, Shell, Edge, winget.
const NEVER_PREFIX: &[&str] = &[
    "Microsoft.VCLibs.",
    "Microsoft.NET.",
    "Microsoft.UI.Xaml.",
    "Microsoft.WindowsAppRuntime.",
    "Microsoft.Winget.",
    "MicrosoftWindows.Client.",
    "Microsoft.MicrosoftEdge",
    "Microsoft.Edge",
    "Microsoft.WebView2",
    "Microsoft.Windows.ShellExperience",
    "windows.",
];

/// Steht der Paketname auf der Negativliste? (Gross/Klein egal.)
pub fn is_never(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n.is_empty() || NEVER_EXACT.iter().any(|x| x.to_ascii_lowercase() == n) || NEVER_PREFIX.iter().any(|p| n.starts_with(&p.to_ascii_lowercase()))
}

// ---------------------------------------------------------------------------
// Installierte Pakete und Auflösung (rein, getestet)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPkg {
    pub name: String,
    pub full_name: String,
    pub family: String,
    pub version: String,
    pub is_framework: bool,
    /// SignatureKind = System
    pub system: bool,
}

/// Darf dieses installierte Paket überhaupt angefasst werden?
pub fn removable(p: &InstalledPkg) -> bool {
    !p.is_framework && !p.system && !is_never(&p.name)
}

/// Feste ID → installierte Pakete (nur erlaubte). Unbekannte ID → Err.
pub fn resolve<'a>(id: &str, installed: &'a [InstalledPkg]) -> Result<Vec<&'a InstalledPkg>, String> {
    let a = app(id).ok_or_else(|| format!("Unbekannte App: {}", short(id)))?;
    Ok(installed.iter().filter(|p| a.packages.iter().any(|n| n.eq_ignore_ascii_case(&p.name)) && removable(p)).collect())
}

/// Zeile der Seite: welche Apps der Liste sind installiert?
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRow {
    pub id: String,
    pub label: String,
    pub publisher: String,
    pub summary: String,
    pub win: Win,
    pub category: Category,
    pub recommended: bool,
    pub note: Option<String>,
    /// installierte Version (erstes Paket)
    pub version: String,
    /// Grund, warum die Zeile gesperrt ist (Richtlinie) – None = wählbar
    pub locked: Option<String>,
}

pub fn rows(installed: &[InstalledPkg]) -> Vec<AppRow> {
    APPS.iter()
        .filter_map(|a| {
            let found = resolve(a.id, installed).ok()?;
            let first = found.first()?;
            Some(AppRow {
                id: a.id.into(),
                label: a.label.into(),
                publisher: a.publisher.into(),
                summary: a.summary.into(),
                win: a.win,
                category: a.category,
                recommended: a.recommended,
                note: a.note.map(String::from),
                version: first.version.clone(),
                locked: None,
            })
        })
        .collect()
}

/// Gekürzt und ohne Steuerzeichen (für Meldungen mit fremden Eingaben).
pub fn short(s: &str) -> String {
    let t: String = s.chars().filter(|c| !c.is_control()).take(60).collect();
    if s.chars().count() > 60 {
        format!("{t}…")
    } else {
        t
    }
}

// ---------------------------------------------------------------------------
// Fehlercodes → deutsche Sätze (rein, getestet)
// Quelle: Learn „Troubleshooting packaging, deployment, and query of Windows apps“
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemoveKind {
    Done,
    AlreadyDone,
    NeedsAdmin,
    Refused,
    Failed,
}

pub fn removal_error(hresult: u32) -> (RemoveKind, String) {
    match hresult {
        0 => (RemoveKind::Done, String::new()),
        0x8007_3CF1 => (RemoveKind::AlreadyDone, "Die App ist für dieses Konto nicht (mehr) installiert.".into()),
        0x8007_0005 => (RemoveKind::NeedsAdmin, "Zugriff verweigert – nur mit Adminrechten möglich.".into()),
        0x8007_3CFA => (RemoveKind::Refused, "Windows hat das Entfernen abgelehnt. Manche Apps gehören fest zu Windows und lassen sich nicht entfernen.".into()),
        0x8007_3D02 => (RemoveKind::Failed, "Die App wird gerade benutzt. Bitte schliessen und erneut versuchen.".into()),
        0x8007_3CF6 => (RemoveKind::Failed, "Windows konnte die App nicht abmelden (Details im Ereignisprotokoll „AppXDeployment-Server“).".into()),
        0x8007_3D19 => (RemoveKind::Failed, "Abgebrochen, weil sich ein Benutzer abgemeldet hat.".into()),
        0x8007_3D23 => (RemoveKind::Refused, "In diesem Konto (temporäres Profil) erlaubt Windows keine Änderungen an Apps.".into()),
        0x8007_0057 => (RemoveKind::Failed, "Windows meldet einen ungültigen Aufruf (Fehler 0x80070057).".into()),
        c => (RemoveKind::Failed, format!("Entfernen fehlgeschlagen (Fehler 0x{c:08X}).")),
    }
}

// ---------------------------------------------------------------------------
// Windows-Schicht (dünn)
// ---------------------------------------------------------------------------

/// Installierte Pakete des aktuellen Benutzers. Err = API nicht verfügbar (Grund).
pub fn installed() -> Result<Vec<InstalledPkg>, String> {
    imp::installed()
}

/// Entfernt EIN Paket. Wird nur aus `setup::exec` mit einem aufgelösten, erlaubten Paket aufgerufen –
/// und prüft die Negativliste trotzdem noch einmal.
pub fn remove(p: &InstalledPkg, all_users: bool) -> (RemoveKind, String) {
    if !removable(p) {
        return (RemoveKind::Refused, "Steht auf der Negativliste – Sys-Conf entfernt das nie.".into());
    }
    imp::remove(p, all_users)
}

/// Version des App Installers (enthält winget) – für Anzeige und Bericht.
pub fn app_installer_version(installed: &[InstalledPkg]) -> Option<String> {
    installed.iter().find(|p| p.name.eq_ignore_ascii_case("Microsoft.DesktopAppInstaller")).map(|p| p.version.clone())
}

#[cfg(windows)]
mod imp {
    use super::{removal_error, InstalledPkg, RemoveKind};
    use windows::core::HSTRING;
    use windows::ApplicationModel::Package;
    use windows::Management::Deployment::{PackageManager, RemovalOptions};

    fn version(p: &Package) -> String {
        p.Id().and_then(|id| id.Version()).map(|v| format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision)).unwrap_or_default()
    }

    pub fn installed() -> Result<Vec<InstalledPkg>, String> {
        let pm = PackageManager::new().map_err(|e| format!("Paketverwaltung von Windows nicht verfügbar ({}).", e.message()))?;
        // `FindPackagesForUser("")` der Doku (in windows-rs: …ByUserSecurityId): leerer String =
        // aktueller Benutzer, ohne Adminrechte
        let list = pm.FindPackagesByUserSecurityId(&HSTRING::new()).map_err(|e| format!("Installierte Apps nicht lesbar ({}).", e.message()))?;
        let mut out = Vec::new();
        for p in list {
            let Ok(id) = p.Id() else { continue };
            let name = id.Name().map(|s| s.to_string()).unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            // SignatureKind gibt es ab Windows 10 1607 – Fehler zählt vorsichtshalber als „System“
            let system = p.SignatureKind().map(|k| k == windows::ApplicationModel::PackageSignatureKind::System).unwrap_or(true);
            out.push(InstalledPkg {
                name,
                full_name: id.FullName().map(|s| s.to_string()).unwrap_or_default(),
                family: id.FamilyName().map(|s| s.to_string()).unwrap_or_default(),
                version: version(&p),
                is_framework: p.IsFramework().unwrap_or(true),
                system,
            });
            if out.len() > 5000 {
                break;
            }
        }
        Ok(out)
    }

    fn code_of(e: &windows::core::Error) -> u32 {
        e.code().0 as u32
    }

    pub fn remove(p: &InstalledPkg, all_users: bool) -> (RemoveKind, String) {
        let pm = match PackageManager::new() {
            Ok(pm) => pm,
            Err(e) => return (RemoveKind::Failed, format!("Paketverwaltung nicht verfügbar ({}).", e.message())),
        };
        let full = HSTRING::from(p.full_name.as_str());
        let op = if all_users { pm.RemovePackageWithOptionsAsync(&full, RemovalOptions::RemoveForAllUsers) } else { pm.RemovePackageAsync(&full) };
        // Blockierend warten (wir sind in einem Hintergrund-Thread); nie mittendrin abbrechen
        let result = op.and_then(|o| o.join());
        let (kind, mut text) = match result {
            Ok(r) => {
                let code = r.ExtendedErrorCode().map(|h| h.0 as u32).unwrap_or(0);
                removal_error(code)
            }
            Err(e) => removal_error(code_of(&e)),
        };
        // Für alle Konten: auch für neue Konten nicht mehr bereitstellen (laut Doku nur mit Adminrechten)
        if all_users && matches!(kind, RemoveKind::Done | RemoveKind::AlreadyDone) && !p.family.is_empty() {
            let fam = HSTRING::from(p.family.as_str());
            let dep = pm.DeprovisionPackageForAllUsersAsync(&fam).and_then(|o| o.join());
            let code = match dep {
                Ok(r) => r.ExtendedErrorCode().map(|h| h.0 as u32).unwrap_or(0),
                Err(e) => code_of(&e),
            };
            if code != 0 {
                let (_, why) = removal_error(code);
                text = format!("Entfernt, aber für neue Konten nicht abgemeldet: {why}");
            }
        }
        (kind, text)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{InstalledPkg, RemoveKind};
    pub fn installed() -> Result<Vec<InstalledPkg>, String> {
        Err("Nur unter Windows verfügbar.".into())
    }
    pub fn remove(_p: &InstalledPkg, _all_users: bool) -> (RemoveKind, String) {
        (RemoveKind::Failed, "Nur unter Windows verfügbar.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(name: &str) -> InstalledPkg {
        InstalledPkg { name: name.into(), full_name: format!("{name}_1.0.0.0_x64__8wekyb3d8bbwe"), family: format!("{name}_8wekyb3d8bbwe"), version: "1.0.0.0".into(), is_framework: false, system: false }
    }

    #[test]
    fn ids_eindeutig_und_sauber() {
        for (i, a) in APPS.iter().enumerate() {
            assert!(!APPS[..i].iter().any(|b| b.id == a.id), "doppelt: {}", a.id);
            assert!(a.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'), "{}", a.id);
            assert!(!a.packages.is_empty());
            assert!(!a.label.contains('\u{df}') && !a.summary.contains('\u{df}'), "ss statt Eszett");
            for p in a.packages {
                assert!(!p.contains('_'), "{p}: nur der Name, nie Version/Familie");
            }
        }
    }

    /// Regel 12/13: Kein Eintrag der festen Liste passt auf die Negativliste.
    #[test]
    fn feste_liste_nie_auf_negativliste() {
        for a in APPS {
            for p in a.packages {
                assert!(!is_never(p), "{} ({p}) steht auf der Negativliste", a.id);
            }
        }
    }

    #[test]
    fn negativliste() {
        for n in [
            "Microsoft.WindowsStore",
            "microsoft.windowsstore",
            "Microsoft.DesktopAppInstaller",
            "Microsoft.SecHealthUI",
            "Microsoft.Windows.ShellExperienceHost",
            "Microsoft.Windows.StartMenuExperienceHost",
            "MicrosoftWindows.Client.CBS",
            "Microsoft.Windows.Search",
            "Microsoft.Windows.Cortana",
            "Microsoft.WindowsTerminal",
            "windows.immersivecontrolpanel",
            "Microsoft.MicrosoftEdge.Stable",
            "Microsoft.WebView2Runtime",
            "Microsoft.VCLibs.140.00",
            "Microsoft.NET.Native.Framework.2.2",
            "Microsoft.UI.Xaml.2.8",
            "Microsoft.WindowsAppRuntime.1.5",
            "Microsoft.Winget.Source",
            "",
        ] {
            assert!(is_never(n), "{n:?} muss auf der Negativliste stehen");
        }
        assert!(!is_never("Microsoft.BingNews"));
    }

    #[test]
    fn aufloesung_id_zu_paket() {
        let installed = vec![pkg("Microsoft.BingNews"), pkg("microsoft.gamingapp"), pkg("Microsoft.XboxApp"), pkg("Microsoft.WindowsStore")];
        let r = resolve("bing_news", &installed).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].name, "Microsoft.BingNews");
        // mehrere Pakete pro ID, Gross/Klein egal
        assert_eq!(resolve("xbox", &installed).unwrap().len(), 2);
        // nicht installiert → leer
        assert!(resolve("clipchamp", &installed).unwrap().is_empty());
        // unbekannte ID und direkter Paketname werden abgewiesen
        assert!(resolve("gibts_nicht", &installed).is_err());
        assert!(resolve("Microsoft.WindowsStore", &installed).is_err(), "Paketname statt ID");
        assert!(resolve("Microsoft.BingNews", &installed).is_err(), "Paketname statt ID");
        // Framework/System wird nie aufgelöst
        let mut fw = pkg("Microsoft.BingNews");
        fw.is_framework = true;
        assert!(resolve("bing_news", &[fw]).unwrap().is_empty());
        let mut sys = pkg("Microsoft.BingNews");
        sys.system = true;
        assert!(resolve("bing_news", &[sys]).unwrap().is_empty());
    }

    #[test]
    fn entfernen_lehnt_negativliste_immer_ab() {
        // Auch wenn ein solches Paket irgendwie bis hierher käme
        let (k, why) = remove(&pkg("Microsoft.WindowsStore"), false);
        assert_eq!(k, RemoveKind::Refused);
        assert!(why.contains("Negativliste"));
        let (k, _) = remove(&pkg("Microsoft.DesktopAppInstaller"), true);
        assert_eq!(k, RemoveKind::Refused);
        let mut fw = pkg("Microsoft.BingNews");
        fw.is_framework = true;
        assert_eq!(remove(&fw, false).0, RemoveKind::Refused);
    }

    #[test]
    fn zeilen_nur_installierte() {
        let installed = vec![pkg("Microsoft.BingWeather"), pkg("Clipchamp.Clipchamp")];
        let r = rows(&installed);
        let ids: Vec<_> = r.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["bing_weather", "clipchamp"], "Reihenfolge der Liste, nur installierte");
        assert_eq!(r[0].version, "1.0.0.0");
    }

    #[test]
    fn fehlercodes_auf_deutsch() {
        assert_eq!(removal_error(0).0, RemoveKind::Done);
        assert_eq!(removal_error(0x8007_3CF1).0, RemoveKind::AlreadyDone);
        assert_eq!(removal_error(0x8007_0005).0, RemoveKind::NeedsAdmin);
        let (k, t) = removal_error(0x8007_3CFA);
        assert_eq!(k, RemoveKind::Refused);
        assert!(t.contains("gehören fest zu Windows"));
        assert!(removal_error(0x8007_3D02).1.contains("schliessen"));
        let (k, t) = removal_error(0x8000_4005);
        assert_eq!(k, RemoveKind::Failed);
        assert!(t.contains("0x80004005"), "unbekannt: Code als Hex");
        for c in [0x8007_3CF1u32, 0x8007_0005, 0x8007_3CFA, 0x8007_3D02, 0xDEAD_BEEF] {
            assert!(!removal_error(c).1.contains('\u{df}'));
        }
    }

    #[test]
    fn kurz_und_ohne_steuerzeichen() {
        assert_eq!(short("a\nb"), "ab");
        assert!(short(&"x".repeat(100)).ends_with('…'));
    }

    #[test]
    fn app_installer_version_lesen() {
        let mut p = pkg("Microsoft.DesktopAppInstaller");
        p.version = "1.24.1.0".into();
        assert_eq!(app_installer_version(&[p]).as_deref(), Some("1.24.1.0"));
        assert_eq!(app_installer_version(&[]), None);
    }
}
