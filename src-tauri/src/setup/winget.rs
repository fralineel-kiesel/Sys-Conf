//! Bereich „Programme“ – Installation über **winget** (Windows-Paket-Manager).
//!
//! Warum ein externes Programm? Für das Installieren gibt es keine native, dokumentierte API, die
//! ohne weitere Abhängigkeiten auskommt. `winget.exe` ist darum die **einzige Ausnahme** von
//! „keine externen Programme zum Schreiben“ (CLAUDE.md, Regel 14). Dafür gilt streng:
//! * fester Pfad `%LOCALAPPDATA%\Microsoft\WindowsApps\winget.exe` (keine PATH-Suche),
//! * festes Argument-Array ohne Shell (kein `cmd /c`, kein PowerShell), `CREATE_NO_WINDOW`,
//! * nur `install --id <ID> --exact --source winget --silent --disable-interactivity`, mit dem
//!   Lizenzhäkchen zusätzlich `--accept-package-agreements --accept-source-agreements`,
//! * IDs aus der kuratierten Liste oder – aus einem Preset – nach der strengen Regel `valid_custom_id`,
//! * Ergebnis **nur über den Exit-Code**; die Ausgabe wird nur bereinigt angezeigt, nie ausgewertet,
//!   nie gespeichert, nie protokolliert,
//! * Zeitlimit pro Paket, danach wird der Prozess beendet. Abbrechen gilt nach dem laufenden Paket.
//!
//! Sys-Conf selbst macht keine HTTP-Anfragen – das Netzwerk benutzt allein winget.
//! Quellen (IDs im Repository microsoft/winget-pkgs, Rückgabecodes aus winget-cli):
//! `docs/einrichten-quellen.md`.

use serde::Serialize;
use std::time::Duration;

pub struct Program {
    pub id: &'static str,
    pub name: &'static str,
    pub publisher: &'static str,
    pub summary: &'static str,
    /// Hinweis in der Zeile UND im Anwenden-Sheet (z. B. Lizenz im Firmeneinsatz); None = keiner
    pub note: Option<&'static str>,
    /// Gruppe in der Oberfläche (Etappe 7: „Browser“ steht oberhalb der übrigen Programme)
    pub group: Group,
    /// Link-ID der Herstellerseite (`links.rs`, Regel 21) – nur bei Browsern
    pub link: Option<&'static str>,
    /// Für wen winget installiert (laut Manifest in microsoft/winget-pkgs, siehe docs/einrichten-quellen.md)
    pub scope: Scope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Browser,
    Other,
}

/// Installationsbereich. winget wählt ohne Vorgabe den Installer „für den aktuellen Benutzer“, wenn
/// das Manifest einen anbietet (winget-cli doc/Settings.md, „Preferences and Requirements“).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// für alle Konten (Programme-Ordner)
    Machine,
    /// nur für das Konto, unter dem winget läuft
    User,
}

/// WizTree: laut EULA (diskanalyzer.com/eula) nur privat gratis, im Firmeneinsatz ein „Supporter Code“ pro Standort.
pub const WIZTREE_NOTE: &str = "Nur privat gratis. In Firmen braucht es eine Lizenz (Supporter-Code) pro Standort.";
/// iTunes: Apple-Supportseite support.apple.com/118290 (Podcasts und Hörbücher weiterhin in iTunes).
pub const ITUNES_NOTE: &str = "Apple empfiehlt Apple Music, Apple TV und Apple-Geräte aus dem Store. iTunes für Podcasts und Hörbücher.";

/// Mullvad: Manifest bietet nur `Scope: user`.
pub const MULLVAD_NOTE: &str = "Wird nur für das aktuelle Konto installiert";
/// Helium: Versionen 0.x (Manifest 0.23.1.1 am 16.12.2026).
pub const HELIUM_NOTE: &str = "Junges Projekt (Version 0.x)";

/// Kuratierte Liste. Keine Programme mit Werbe-/Bundle-Installern, kein Fernzugriff.
/// Browser zuerst (Etappe 7, Manifeste am 16.12.2026 geprüft, docs/einrichten-quellen.md).
pub const CURATED: &[Program] = &[
    Program { id: "Google.Chrome", name: "Google Chrome", publisher: "Google LLC", summary: "Webbrowser von Google.", note: None, group: Group::Browser, link: Some("vendor-chrome"), scope: Scope::Machine },
    Program { id: "Mozilla.Firefox.de", name: "Mozilla Firefox (Deutsch)", publisher: "Mozilla", summary: "Freier Webbrowser, deutsche Ausgabe.", note: None, group: Group::Browser, link: Some("vendor-firefox"), scope: Scope::Machine },
    Program { id: "MullvadVPN.MullvadBrowser", name: "Mullvad Browser", publisher: "Mullvad VPN", summary: "Browser mit starkem Schutz der Privatsphäre (auf Basis von Tor Browser).", note: Some(MULLVAD_NOTE), group: Group::Browser, link: Some("vendor-mullvad"), scope: Scope::User },
    Program { id: "ImputNet.Helium", name: "Helium", publisher: "The Helium Authors", summary: "Schlanker Browser auf Basis von Chromium, ohne Werbung und Telemetrie.", note: Some(HELIUM_NOTE), group: Group::Browser, link: Some("vendor-helium"), scope: Scope::User },
    Program { id: "Vivaldi.Vivaldi", name: "Vivaldi", publisher: "Vivaldi Technologies AS.", summary: "Browser mit vielen Einstellungen, auf Basis von Chromium.", note: None, group: Group::Browser, link: Some("vendor-vivaldi"), scope: Scope::User },
    Program { id: "Brave.Brave", name: "Brave", publisher: "Brave Software Inc", summary: "Browser mit eingebautem Werbe- und Tracker-Blocker.", note: None, group: Group::Browser, link: Some("vendor-brave"), scope: Scope::User },
    Program { id: "DuckDuckGo.DesktopBrowser", name: "DuckDuckGo", publisher: "DuckDuckGo", summary: "Browser mit Tracker-Schutz von DuckDuckGo.", note: None, group: Group::Browser, link: Some("vendor-duckduckgo"), scope: Scope::User },
    Program { id: "7zip.7zip", name: "7-Zip", publisher: "Igor Pavlov", summary: "Packprogramm (ZIP, 7z, RAR entpacken).", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "VideoLAN.VLC", name: "VLC media player", publisher: "VideoLAN", summary: "Spielt fast alle Video- und Audioformate.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "Mozilla.Thunderbird", name: "Mozilla Thunderbird", publisher: "Mozilla", summary: "E-Mail-Programm.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "Notepad++.Notepad++", name: "Notepad++", publisher: "Notepad++ Team", summary: "Texteditor für Konfigurationsdateien und Skripte.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "Adobe.Acrobat.Reader.64-bit", name: "Adobe Acrobat Reader (64-bit)", publisher: "Adobe", summary: "PDF-Dateien lesen und ausfüllen.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "TheDocumentFoundation.LibreOffice", name: "LibreOffice", publisher: "The Document Foundation", summary: "Freie Büro-Programme (Text, Tabellen, Präsentationen).", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "Microsoft.PowerToys", name: "PowerToys", publisher: "Microsoft Corporation", summary: "Zusatzwerkzeuge für Windows.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "Microsoft.WindowsTerminal", name: "Windows Terminal", publisher: "Microsoft Corporation", summary: "Moderne Konsole mit Tabs.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "WinDirStat.WinDirStat", name: "WinDirStat", publisher: "The WinDirStat Team", summary: "Zeigt, was den Speicherplatz belegt.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "REALiX.HWiNFO", name: "HWiNFO", publisher: "Martin Malik, REALiX s.r.o.", summary: "Detaillierte Hardware-Infos und Sensoren.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    // Etappe 6 (IDs in microsoft/winget-pkgs am 08.12.2026 geprüft, docs/einrichten-quellen.md)
    Program { id: "AntibodySoftware.WizTree", name: "WizTree", publisher: "Antibody Software", summary: "Zeigt sehr schnell, was den Speicherplatz belegt.", note: Some(WIZTREE_NOTE), group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "voidtools.Everything", name: "Everything", publisher: "voidtools", summary: "Findet Dateien nach Namen in Sekunden.", note: None, group: Group::Other, link: None, scope: Scope::Machine },
    Program { id: "Apple.iTunes", name: "iTunes", publisher: "Apple Inc.", summary: "Musik, Podcasts und Hörbücher von Apple.", note: Some(ITUNES_NOTE), group: Group::Other, link: None, scope: Scope::Machine },
];

/// Alte IDs, die auf einen Eintrag der Liste zeigen (Etappe 7). `Mozilla.Firefox` installiert laut
/// Manifest die englische Ausgabe (Installer `en-US`); alte Presets bekommen die deutsche.
pub const ALIASES: &[(&str, &str)] = &[("Mozilla.Firefox", "Mozilla.Firefox.de")];

/// Eintrag der kuratierten Liste – auch über einen Alias (gross/klein egal wie bei winget).
pub fn curated(id: &str) -> Option<&'static Program> {
    let id = ALIASES.iter().find(|(old, _)| old.eq_ignore_ascii_case(id)).map(|(_, new)| *new).unwrap_or(id);
    CURATED.iter().find(|p| p.id.eq_ignore_ascii_case(id))
}

/// Dieselbe ID nach Auflösung des Alias (für den Doppel-Vergleich in Presets und im Plan).
pub fn canonical(id: &str) -> String {
    curated(id).map(|p| p.id.to_string()).unwrap_or_else(|| id.to_string())
}

/// Hinweis bei Programmen „nur dieses Konto“, wenn Sys-Conf unter einem anderen Konto läuft
/// als das angemeldete (erhöht mit Passwort eines Administrators).
pub fn other_account_note(run_as: &str, session: &str) -> String {
    format!("Sys-Conf läuft unter dem Konto „{run_as}“, angemeldet ist „{session}“: Dieses Programm wird für „{run_as}“ installiert, nicht für „{session}“.")
}

/// Kurzfassung, wenn sich die Konten nicht vergleichen lassen.
pub const ADMIN_SCOPE_NOTE: &str = "Wird für das Konto installiert, unter dem Sys-Conf läuft. Ist das ein anderes Administratorkonto (Passwort statt Bestätigung), landet es dort.";

pub const MAX_ID_LEN: usize = 128;

/// Strenge Regel für eigene IDs aus Presets: `^[A-Za-z0-9][A-Za-z0-9._+-]{0,127}$`, mindestens ein
/// Punkt, kein Punkt am Ende, keine zwei Punkte hintereinander. Damit sind Leerzeichen,
/// Anführungszeichen, Pfade (`\`, `/`, `:`), URLs und Optionen (`-…`) ausgeschlossen.
pub fn valid_custom_id(id: &str) -> bool {
    let b = id.as_bytes();
    !b.is_empty()
        && b.len() <= MAX_ID_LEN
        && b[0].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'+' | b'-'))
        && b.contains(&b'.')
        && !id.ends_with('.')
        && !id.contains("..")
}

/// Die einzigen Bausteine, die je an winget gehen (Test prüft das).
pub const ALLOWED_FLAGS: &[&str] = &["install", "--id", "--exact", "--source", "winget", "--silent", "--disable-interactivity", "--accept-package-agreements", "--accept-source-agreements"];

/// Niemals (Test prüft, dass keines davon je vorkommt).
pub const FORBIDDEN: &[&str] = &[
    "--override", "--custom", "--location", "-l", "--ignore-security-hash", "--allow-reboot", "--force", "msstore", "source", "settings", "configure", "import", "export",
    "uninstall", "upgrade", "-o", "--interactive", "-i", "--manifest", "-m", "--header",
];

/// Argumente für EIN Paket. Err = ID ungültig (wird nie ausgeführt).
pub fn build_args(id: &str, accept_licenses: bool) -> Result<Vec<String>, String> {
    if !valid_custom_id(id) {
        return Err("Ungültige Paket-ID – wird nicht ausgeführt.".into());
    }
    let mut a: Vec<String> = ["install", "--id", id, "--exact", "--source", "winget", "--silent", "--disable-interactivity"].iter().map(|s| s.to_string()).collect();
    if accept_licenses {
        a.push("--accept-package-agreements".into());
        a.push("--accept-source-agreements".into());
    }
    // Zweite Sicherung: jeder Baustein ausser der ID steht auf der Erlaubt-Liste, keiner auf der Verbots-Liste
    let ok = a.iter().enumerate().all(|(i, x)| (i == 2 || ALLOWED_FLAGS.contains(&x.as_str())) && !FORBIDDEN.iter().any(|f| x.eq_ignore_ascii_case(f)));
    if !ok {
        return Err("Interner Fehler: unerlaubter Baustein – wird nicht ausgeführt.".into());
    }
    Ok(a)
}

// ---------------------------------------------------------------------------
// Exit-Code → Ergebnis (rein, getestet). Quelle: winget-cli returnCodes.md
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    Installed,
    AlreadyInstalled,
    RebootNeeded,
    Skipped,
    Failed,
}

pub fn exit_outcome(code: i32) -> (InstallKind, String) {
    let c = code as u32;
    use InstallKind::*;
    let (k, t): (InstallKind, &str) = match c {
        0 => (Installed, "Installiert."),
        0x8A15_010D => (AlreadyInstalled, "Eine Version dieses Programms ist schon installiert."),
        0x8A15_010E => (AlreadyInstalled, "Eine neuere Version ist schon installiert."),
        0x8A15_0061 => (AlreadyInstalled, "Das Programm ist schon installiert."),
        0x8A15_002B => (AlreadyInstalled, "Schon installiert – keine Aktualisierung nötig."),
        0x8A15_0109 => (RebootNeeded, "Installiert – zum Abschluss ist ein Neustart nötig. Sys-Conf startet nicht neu."),
        0x8A15_010B => (RebootNeeded, "Der Installer verlangt einen Neustart. Sys-Conf startet nicht neu – bitte selbst neu starten."),
        0x8A15_010A => (Failed, "Fehlgeschlagen: Windows verlangt zuerst einen Neustart, dann erneut versuchen."),
        0x8A15_010F | 0x8A15_003A => (Failed, "Durch eine Richtlinie deiner Organisation blockiert. Bitte bei der IT nachfragen."),
        0x8A15_0014 => (Failed, "Paket nicht gefunden (in der Quelle „winget“)."),
        0x8A15_0046 => (Failed, "Die Bedingungen der winget-Quelle wurden nicht akzeptiert."),
        0x8A15_0041 => (Failed, "Die Lizenzbedingungen des Pakets wurden nicht akzeptiert."),
        0x8A15_0107 | 0x8A15_0086 => (Failed, "Keine Internetverbindung. Bitte verbinden und erneut versuchen."),
        0x8A15_0008 => (Failed, "Herunterladen fehlgeschlagen (Internet oder Server des Herstellers)."),
        0x8A15_0011 => (Failed, HASH_MISMATCH_TEXT),
        0x8A15_002D => (Failed, "Der Installer hat die Sicherheitsprüfung nicht bestanden – nicht installiert."),
        0x8A15_010C => (Skipped, "Die Installation wurde abgebrochen."),
        0x8A15_0101 | 0x8A15_0103 | 0x8A15_0111 => (Failed, "Das Programm oder eine Datei davon ist gerade in Gebrauch. Bitte schliessen und erneut versuchen."),
        0x8A15_0102 => (Failed, "Es läuft schon eine andere Installation. Bitte später erneut versuchen."),
        0x8A15_0105 => (Failed, "Nicht genug Speicherplatz."),
        0x8A15_0106 => (Failed, "Nicht genug Arbeitsspeicher. Andere Programme schliessen und erneut versuchen."),
        0x8A15_0104 | 0x8A15_0110 => (Failed, "Eine benötigte Komponente fehlt oder liess sich nicht installieren."),
        0x8A15_0010 => (Failed, "Für dieses System gibt es keinen passenden Installer."),
        0x8A15_0056 => (Failed, "Dieser Installer lässt sich nicht mit Adminrechten ausführen. Sys-Conf ohne Adminrechte starten und erneut versuchen."),
        0x8A15_007D => (Failed, "Mit Adminrechten nicht erlaubt. Sys-Conf ohne Adminrechte starten und erneut versuchen."),
        0x8A15_0019 => (Failed, "Braucht Adminrechte."),
        0x8A15_0108 => (Failed, "Fehler bei der Installation. Bitte beim Hersteller nachfragen."),
        // winget-cli InstallFlow.cpp: Installer mit einem Fehlercode beendet, den das Manifest nicht kennt
        0x8A15_0006 => (Failed, INSTALLER_FAILED_TEXT),
        0x8A15_006D => (Failed, "Ein benötigter Dienst ist beschäftigt. Bitte später erneut versuchen."),
        0x8A15_0005 | 0x8A15_006A => (Skipped, "winget wurde beendet (Abbruchsignal)."),
        _ => return (Failed, format!("Fehlgeschlagen (Code 0x{c:08X}).")),
    };
    (k, t.to_string())
}

/// `0x8A150011` (APPINSTALLER_CLI_ERROR_INSTALLER_HASH_MISMATCH): Vorgabe von Lino, Etappe 7.
pub const HASH_MISMATCH_TEXT: &str = "Die Datei beim Hersteller passt nicht zur Prüfsumme in winget, meist weil gerade eine neue Version erschienen ist. Nicht installiert. Später erneut versuchen oder von der Herstellerseite laden.";

/// `0x8A150006`: Der Installer selbst hat mit einem Fehler aufgehört (Code in der Ausgabe).
pub const INSTALLER_FAILED_TEXT: &str = "Der Installer des Herstellers hat mit einem Fehler aufgehört (Code in der Ausgabe von winget). Installer für alle Konten können ohne Adminrechte scheitern – dann Sys-Conf als Administrator starten und erneut versuchen.";

/// Zeitüberschreitung (Prozess beendet).
pub const TIMEOUT_TEXT: &str = "Zeitüberschreitung – winget wurde nach 15 Minuten beendet. Ob das Programm teilweise installiert ist, zeigt „Installierte Apps“.";

/// Höchstdauer pro Paket.
pub const TIMEOUT: Duration = Duration::from_secs(15 * 60);

// ---------------------------------------------------------------------------
// Ausgabe bereinigen (rein, getestet) – nur zur Anzeige, als Text, nie als HTML
// ---------------------------------------------------------------------------

pub const OUTPUT_LINES: usize = 12;
pub const OUTPUT_MAX: usize = 2000;

/// Steuerzeichen, ANSI-Farben und Fortschrittsbalken entfernen; nur die letzten Zeilen,
/// höchstens `OUTPUT_MAX` Zeichen.
pub fn clean_output(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    // \r ohne \n = Fortschritt überschreibt dieselbe Zeile → nur das Letzte behalten
    for line in raw.split('\n') {
        let last = line.rsplit('\r').find(|s| !s.trim().is_empty()).unwrap_or("");
        let text = strip_ansi(last);
        let text: String = text.chars().filter(|c| !c.is_control() || *c == '\t').map(|c| if c == '\t' { ' ' } else { c }).collect();
        let t = text.trim();
        if t.is_empty() || is_progress(t) {
            continue;
        }
        lines.push(t.to_string());
    }
    let start = lines.len().saturating_sub(OUTPUT_LINES);
    let joined = lines[start..].join("\n");
    if joined.chars().count() > OUTPUT_MAX {
        let skip = joined.chars().count() - OUTPUT_MAX;
        format!("…{}", joined.chars().skip(skip + 1).collect::<String>())
    } else {
        joined
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            // ESC [ … Buchstabe  bzw. ESC ] … BEL
            match it.peek() {
                Some('[') => {
                    it.next();
                    for d in it.by_ref() {
                        if d.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
                Some(']') => {
                    it.next();
                    for d in it.by_ref() {
                        if d == '\u{7}' {
                            break;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Fortschrittsbalken und Drehstriche: „██████▒▒▒  2.00 MB / 5.00 MB“, „-“, „\“, „|“, „/“.
fn is_progress(t: &str) -> bool {
    let bars = t.chars().filter(|c| matches!(c, '█' | '▒' | '░' | '▓')).count();
    bars >= 3 || matches!(t, "-" | "\\" | "|" | "/")
}

// ---------------------------------------------------------------------------
// Verfügbarkeit, Ausführen (Windows-Schicht)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WingetInfo {
    pub available: bool,
    /// Version des App Installers (enthält winget), falls bekannt
    pub version: Option<String>,
    /// Erklärung, wenn nicht verfügbar
    pub reason: String,
}

pub const MISSING_TEXT: &str = "winget ist auf diesem Konto nicht verfügbar. winget gehört zum „App Installer“ aus dem Microsoft Store. Es fehlt z. B. unter Windows 10 ohne App Installer, in der Windows-Sandbox oder in einem Konto, das noch nie angemeldet war. Läuft Sys-Conf unter einem anderen Administratorkonto (Passwort statt Bestätigung), gilt das winget dieses Kontos. Sys-Conf installiert den App Installer nicht selbst.";

pub fn info(app_installer: Option<String>) -> WingetInfo {
    match imp::exe_path() {
        Some(_) => WingetInfo { available: true, version: app_installer, reason: String::new() },
        None => WingetInfo { available: false, version: app_installer, reason: MISSING_TEXT.into() },
    }
}

pub struct RunOutput {
    pub kind: InstallKind,
    pub text: String,
    /// bereinigte letzte Zeilen (nur Anzeige)
    pub output: String,
}

/// EIN Paket installieren (blockiert bis fertig oder Zeitlimit).
pub fn install(id: &str, accept_licenses: bool) -> RunOutput {
    let args = match build_args(id, accept_licenses) {
        Ok(a) => a,
        Err(e) => return RunOutput { kind: InstallKind::Skipped, text: e, output: String::new() },
    };
    imp::run(&args)
}

#[cfg(windows)]
mod imp {
    use super::{clean_output, exit_outcome, InstallKind, RunOutput, MISSING_TEXT, TIMEOUT, TIMEOUT_TEXT};
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    /// Nur so viel Ausgabe aufheben (wird ohnehin auf die letzten Zeilen gekürzt).
    const KEEP_BYTES: usize = 64 * 1024;

    /// `%LOCALAPPDATA%\Microsoft\WindowsApps\winget.exe` – ein App-Ausführungsalias (Reparse-Punkt),
    /// darum `symlink_metadata` statt `exists`.
    pub fn exe_path() -> Option<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA")?;
        let p = PathBuf::from(base).join(r"Microsoft\WindowsApps\winget.exe");
        if !p.is_absolute() {
            return None;
        }
        std::fs::symlink_metadata(&p).ok().map(|_| p)
    }

    fn pump(mut r: impl Read + Send + 'static, buf: Arc<Mutex<Vec<u8>>>) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n) = r.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                let mut b = buf.lock().unwrap_or_else(|e| e.into_inner());
                b.extend_from_slice(&chunk[..n]);
                if b.len() > KEEP_BYTES {
                    let cut = b.len() - KEEP_BYTES;
                    b.drain(..cut);
                }
            }
        })
    }

    pub fn run(args: &[String]) -> RunOutput {
        let Some(exe) = exe_path() else {
            return RunOutput { kind: InstallKind::Skipped, text: MISSING_TEXT.into(), output: String::new() };
        };
        // Festes Argument-Array, keine Shell, kein Fenster
        let child = Command::new(&exe).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return RunOutput { kind: InstallKind::Failed, text: format!("winget liess sich nicht starten ({e})."), output: String::new() },
        };
        let buf = Arc::new(Mutex::new(Vec::new()));
        let t1 = child.stdout.take().map(|o| pump(o, buf.clone()));
        let t2 = child.stderr.take().map(|o| pump(o, buf.clone()));
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) if start.elapsed() > TIMEOUT => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(250)),
                Err(_) => break None,
            }
        };
        for t in [t1, t2].into_iter().flatten() {
            let _ = t.join();
        }
        let raw = { buf.lock().unwrap_or_else(|e| e.into_inner()).clone() };
        let output = clean_output(&String::from_utf8_lossy(&raw));
        match status {
            Some(s) => {
                let code = s.code().unwrap_or(-1);
                let (kind, text) = exit_outcome(code);
                RunOutput { kind, text, output }
            }
            None => RunOutput { kind: InstallKind::Failed, text: TIMEOUT_TEXT.into(), output },
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{InstallKind, RunOutput, MISSING_TEXT};
    use std::path::PathBuf;
    pub fn exe_path() -> Option<PathBuf> {
        None
    }
    pub fn run(_args: &[String]) -> RunOutput {
        RunOutput { kind: InstallKind::Skipped, text: MISSING_TEXT.into(), output: String::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kuratierte_liste_sauber() {
        for (i, p) in CURATED.iter().enumerate() {
            assert!(valid_custom_id(p.id), "{}", p.id);
            assert!(!CURATED[..i].iter().any(|q| q.id.eq_ignore_ascii_case(p.id)), "doppelt: {}", p.id);
            assert!(!p.summary.contains('\u{df}') && !p.name.contains('\u{df}'));
        }
        assert!(curated("7zip.7zip").is_some());
        assert!(curated("7ZIP.7ZIP").is_some(), "winget-IDs sind nicht gross/klein-empfindlich");
        assert!(curated("CCleaner.CCleaner").is_none());
    }

    #[test]
    fn browser_gruppe() {
        let browsers: Vec<&str> = CURATED.iter().filter(|p| p.group == Group::Browser).map(|p| p.id).collect();
        assert_eq!(
            browsers,
            ["Google.Chrome", "Mozilla.Firefox.de", "MullvadVPN.MullvadBrowser", "ImputNet.Helium", "Vivaldi.Vivaldi", "Brave.Brave", "DuckDuckGo.DesktopBrowser"]
        );
        // Browser stehen vor den übrigen Programmen, und jeder hat eine Herstellerseite aus links.rs
        let first_other = CURATED.iter().position(|p| p.group == Group::Other).unwrap();
        assert!(CURATED[..first_other].iter().all(|p| p.group == Group::Browser));
        assert!(CURATED[first_other..].iter().all(|p| p.group == Group::Other));
        for p in CURATED {
            match p.group {
                Group::Browser => assert!(crate::links::url_for(p.link.unwrap()).is_ok(), "{}", p.id),
                Group::Other => assert!(p.link.is_none(), "{}", p.id),
            }
        }
        // Die englische ID steht nicht mehr in der Liste (keine Doppel)
        assert!(!CURATED.iter().any(|p| p.id == "Mozilla.Firefox"));
        assert_eq!(curated("MullvadVPN.MullvadBrowser").unwrap().note, Some(MULLVAD_NOTE));
        assert_eq!(curated("ImputNet.Helium").unwrap().note, Some(HELIUM_NOTE));
        assert_eq!(curated("Google.Chrome").unwrap().scope, Scope::Machine);
        assert_eq!(curated("DuckDuckGo.DesktopBrowser").unwrap().scope, Scope::User);
    }

    #[test]
    fn firefox_alias() {
        assert_eq!(curated("Mozilla.Firefox").unwrap().id, "Mozilla.Firefox.de");
        assert_eq!(curated("mozilla.firefox").unwrap().id, "Mozilla.Firefox.de");
        assert_eq!(canonical("Mozilla.Firefox"), "Mozilla.Firefox.de");
        assert_eq!(canonical("Vendor.Tool"), "Vendor.Tool");
        assert!(curated("Mozilla.Firefox.en").is_none());
        for (old, new) in ALIASES {
            assert!(valid_custom_id(old) && CURATED.iter().any(|p| &p.id == new));
            assert!(!CURATED.iter().any(|p| p.id.eq_ignore_ascii_case(old)), "Alias darf nicht selbst in der Liste stehen");
        }
    }

    #[test]
    fn hash_fehler_text() {
        let (k, t) = exit_outcome(0x8A15_0011u32 as i32);
        assert_eq!(k, InstallKind::Failed);
        assert_eq!(
            t,
            "Die Datei beim Hersteller passt nicht zur Prüfsumme in winget, meist weil gerade eine neue Version erschienen ist. Nicht installiert. Später erneut versuchen oder von der Herstellerseite laden."
        );
        assert!(exit_outcome(0x8A15_0006u32 as i32).1.contains("Adminrechte"));
        // Nie die Prüfsumme umgehen
        for f in ["--ignore-security-hash", "--force"] {
            assert!(FORBIDDEN.contains(&f));
        }
    }

    #[test]
    fn id_regel() {
        for ok in ["7zip.7zip", "Notepad++.Notepad++", "Adobe.Acrobat.Reader.64-bit", "Vendor.App_Name", "A.b"] {
            assert!(valid_custom_id(ok), "{ok}");
        }
        for bad in [
            "",
            "7zip",                    // kein Punkt
            "-7zip.7zip",              // führender Bindestrich (wäre eine Option)
            "--override.x",
            ".start",
            "ende.",
            "a..b",
            "a b.c",                   // Leerzeichen
            "\"a.b\"",                 // Anführungszeichen
            "a.b\"",
            "'a.b'",
            "C:\\Tools\\x.exe",        // Pfad
            "..\\x.y",
            "https://x.example/a.b",   // URL
            "a.b;calc",
            "a.b&calc",
            "a.b|x",
            "a.b\n--force",
            "a.b%PATH%",
        ] {
            assert!(!valid_custom_id(bad), "{bad:?} muss abgewiesen werden");
        }
        assert!(valid_custom_id(&format!("a.{}", "b".repeat(MAX_ID_LEN - 2))));
        assert!(!valid_custom_id(&format!("a.{}", "b".repeat(MAX_ID_LEN - 1))), "zu lang");
    }

    #[test]
    fn argumente_nur_erlaubte_bausteine() {
        for accept in [false, true] {
            for p in CURATED {
                let a = build_args(p.id, accept).unwrap();
                for (i, x) in a.iter().enumerate() {
                    let is_id = i > 0 && a[i - 1] == "--id";
                    assert!(is_id || ALLOWED_FLAGS.contains(&x.as_str()), "unerlaubt: {x}");
                    assert!(!FORBIDDEN.iter().any(|f| x.eq_ignore_ascii_case(f)), "verboten: {x}");
                }
                assert_eq!(&a[..2], ["install", "--id"]);
                assert!(a.contains(&"--exact".to_string()));
                let src = a.iter().position(|x| x == "--source").unwrap();
                assert_eq!(a[src + 1], "winget", "Quelle immer winget");
            }
        }
    }

    #[test]
    fn ohne_lizenzhaekchen_keine_zustimmung() {
        let a = build_args("7zip.7zip", false).unwrap();
        assert!(!a.iter().any(|x| x.starts_with("--accept")));
        let a = build_args("7zip.7zip", true).unwrap();
        assert!(a.contains(&"--accept-package-agreements".to_string()));
        assert!(a.contains(&"--accept-source-agreements".to_string()));
        assert!(build_args("bad id", true).is_err());
        assert!(build_args("--force", true).is_err());
    }

    #[test]
    fn exit_codes() {
        assert_eq!(exit_outcome(0).0, InstallKind::Installed);
        assert_eq!(exit_outcome(0x8A15_010Du32 as i32).0, InstallKind::AlreadyInstalled);
        assert_eq!(exit_outcome(0x8A15_002Bu32 as i32).0, InstallKind::AlreadyInstalled);
        assert_eq!(exit_outcome(0x8A15_0109u32 as i32).0, InstallKind::RebootNeeded);
        let (k, t) = exit_outcome(0x8A15_010Fu32 as i32);
        assert_eq!(k, InstallKind::Failed);
        assert!(t.contains("Richtlinie"));
        assert!(exit_outcome(0x8A15_0014u32 as i32).1.contains("nicht gefunden"));
        assert!(exit_outcome(0x8A15_0046u32 as i32).1.contains("Bedingungen"));
        assert!(exit_outcome(0x8A15_0107u32 as i32).1.contains("Internet"));
        assert_eq!(exit_outcome(0x8A15_010Cu32 as i32).0, InstallKind::Skipped);
        // unbekannt, negativ → Hex
        let (k, t) = exit_outcome(-1);
        assert_eq!(k, InstallKind::Failed);
        assert!(t.contains("0xFFFFFFFF"), "{t}");
        assert!(exit_outcome(0x8A15_9999u32 as i32).1.contains("0x8A159999"));
        assert!(exit_outcome(5).1.contains("0x00000005"));
        for c in [0, -1, 0x8A15_0101u32 as i32, 0x8A15_0105u32 as i32] {
            assert!(!exit_outcome(c).1.contains('\u{df}'));
        }
    }

    #[test]
    fn ausgabe_bereinigen() {
        let raw = "Gefunden 7-Zip [7zip.7zip]\r\n\x1b[32mDieses Paket wird dir lizenziert.\x1b[0m\r\n  ██████████▒▒▒▒▒▒  1.00 MB / 1.50 MB\r  ████████████████  1.50 MB / 1.50 MB\r\n-\r\\\r|\r\nErfolgreich installiert\x07\r\n";
        let c = clean_output(raw);
        assert!(!c.contains('\x1b') && !c.contains('\r') && !c.contains('\x07'));
        assert!(!c.contains('█'), "Fortschrittsbalken weg");
        assert!(c.contains("Erfolgreich installiert"));
        assert!(c.contains("Dieses Paket wird dir lizenziert."));
        assert_eq!(c.lines().count(), 3);
        // nur die letzten Zeilen
        let many: String = (0..50).map(|i| format!("Zeile {i}\n")).collect();
        let c = clean_output(&many);
        assert_eq!(c.lines().count(), OUTPUT_LINES);
        assert!(c.ends_with("Zeile 49"));
        // feste Länge
        let long = "x".repeat(10_000);
        assert!(clean_output(&long).chars().count() <= OUTPUT_MAX);
        // HTML bleibt Text (Escaping macht die Anzeige)
        assert_eq!(clean_output("<b>hi</b>"), "<b>hi</b>");
        assert_eq!(clean_output(""), "");
    }
}
