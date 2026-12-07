//! Gruppe „Windows & Treiber“.
//!
//! Datenquellen (alle lokal, ohne Netz, ohne PowerShell):
//! * Version/Edition: `winver::get_windows_version()` (RtlGetVersion + Registry) → feste
//!   Support-Tabelle unten (`WIN11_RELEASES`, Stand `TABLE_AS_OF`) – **muss gepflegt werden**.
//! * Letztes Windows-Update: CBS-Paketliste in der Registry
//!   (`…\Component Based Servicing\Packages\Package_for_RollupFix*`, Zustand „installiert“,
//!   `InstallTimeHigh/Low`). Das sind nur die monatlichen kumulativen Updates (enthalten die
//!   Sicherheitsupdates) – Defender-Signaturen und Treiber stehen dort gar nicht drin.
//! * Neustart ausstehend: Schlüssel `CBS\RebootPending` und `WindowsUpdate\Auto Update\RebootRequired`.
//!   `PendingFileRenameOperations` allein zählt bewusst nicht (setzen viele Installer dauernd).
//! * Laufzeit: GetTickCount64, Schnellstart: `HiberbootEnabled`.
//! * Aktivierung: Software-Licensing-API (wie Infos).
//! * Geräte-Manager: SetupAPI (vorhandene Geräte) + `CM_Get_DevNode_Status`.
//! * Grafiktreiber: wie Infos (Microsoft-Basistreiber erkannt).
//! * Abstürze: Ereignisprotokoll „System“ über `EvtQuery` (wevtapi), 30 Tage.

use super::fmt;
use super::{Finding, Status};
use crate::val::Val;

const G: &str = "windows";

// ---------------------------------------------------------------------------
// Schwellen
// ---------------------------------------------------------------------------

/// Support endet in weniger als 90 Tagen → Hinweis.
pub const SUPPORT_SOON_DAYS: i64 = 90;
/// Letztes kumulatives Update: ab 45 Tagen Hinweis, ab 90 Tagen Problem.
pub const UPDATE_HINT_DAYS: i64 = 45;
pub const UPDATE_PROBLEM_DAYS: i64 = 90;
/// Windows 10 nach Supportende: letztes Sicherheitsupdate höchstens so alt → vermutlich ESU → Hinweis.
pub const WIN10_ESU_MAX_DAYS: i64 = 45;
/// Laufzeit ab 7 Tagen → Hinweis.
pub const UPTIME_HINT_DAYS: u64 = 7;
/// Abstürze in 30 Tagen (Zeitraum steht fest in der Abfrage unten): ab 1 Hinweis, ab 3 Problem.
pub const CRASH_HINT: usize = 1;
pub const CRASH_PROBLEM: usize = 3;
/// Einträge innerhalb dieser Zeit gehören zum selben Absturz (Kernel-Power 41, EventLog 6008
/// und BugCheck 1001 werden alle beim nächsten Start geschrieben).
pub const CRASH_CLUSTER_SECS: i64 = 15 * 60;

// ---------------------------------------------------------------------------
// Support-Tabelle
// ---------------------------------------------------------------------------

/// Stand der Tabelle. Quelle (massgebend): Microsoft „Windows 11 release information“
/// (learn.microsoft.com/windows/release-health/windows11-release-information), Tabelle
/// „Windows 11 current versions by servicing option“, Stand 19.11.2026.
///
/// Hinweis: Die Lifecycle-Seiten von Microsoft nennen dieselben Enddaten teils einen Tag später
/// (Umrechnung der Zeitzone). Massgebend ist die Release-Health-Tabelle oben.
///
/// Es kommen nur Versionen hinein, die auf dieser Microsoft-Seite stehen. Ein Build, der hier
/// fehlt (21H2, Insider, neuere Versionen), bleibt „nicht prüfbar“ – nie „abgelaufen“ geraten.
/// Neue Versionen hier nachtragen (Build, Name, Enddaten)!
pub const TABLE_AS_OF: &str = "Dezember 2026";

/// Supportende einer Edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Letzter Tag mit Updates (Jahr, Monat, Tag)
    Date(i64, u32, u32),
    /// Microsoft führt die Version nur noch mit „End of updates“, ohne Datum.
    Ended,
}

pub struct Release {
    pub build: u32,
    pub name: &'static str,
    /// Home/Pro/Pro Education/Pro for Workstations
    pub consumer_end: End,
    /// Enterprise/Education/IoT Enterprise/Enterprise multi-session
    pub enterprise_end: End,
}

pub const WIN11_RELEASES: &[Release] = &[
    // 22H2 und 23H2: auf der Microsoft-Seite nur noch „End of updates“ (ohne Datum)
    Release { build: 22621, name: "22H2", consumer_end: End::Ended, enterprise_end: End::Ended },
    Release { build: 22631, name: "23H2", consumer_end: End::Ended, enterprise_end: End::Ended },
    // 24H2 Home/Pro: „End of updates“, letzter Tag laut Microsoft 13.10.2026
    Release { build: 26100, name: "24H2", consumer_end: End::Date(2026, 10, 13), enterprise_end: End::Date(2027, 10, 12) },
    Release { build: 26200, name: "25H2", consumer_end: End::Date(2027, 10, 12), enterprise_end: End::Date(2028, 10, 10) },
    Release { build: 26300, name: "26H2", consumer_end: End::Date(2028, 10, 10), enterprise_end: End::Date(2029, 10, 9) },
    // 26H1: nur für neue Geräte ab Anfang 2026 (kein In-Place-Update von 24H2/25H2);
    // steht so in der Microsoft-Tabelle (verfügbar 10.02.2026).
    Release { build: 28000, name: "26H1", consumer_end: End::Date(2028, 3, 14), enterprise_end: End::Date(2029, 3, 13) },
];

/// Windows 10 22H2: Supportende für alle Editionen ausser LTSC.
pub const WIN10_BUILD: u32 = 19045;
pub const WIN10_END: (i64, u32, u32) = (2025, 10, 14);
/// Privat-ESU (Consumer Extended Security Updates) bis längstens.
pub const WIN10_CONSUMER_ESU_END: (i64, u32, u32) = (2027, 10, 12);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditionClass {
    Consumer,
    Enterprise,
    Ltsc,
    Unknown,
}

/// Editionsname aus `winver::edition_label` → Lebenszyklus-Klasse.
pub fn edition_class(label: &str) -> EditionClass {
    if label.contains("LTSC") || label.contains("LTSB") {
        return EditionClass::Ltsc;
    }
    match label {
        "Home" | "Pro" | "Pro for Workstations" | "Pro Education" => EditionClass::Consumer,
        // Spalte „Enterprise/Education/IoT Enterprise/Enterprise multi-session“ bei Microsoft
        "Enterprise" | "Education" | "IoT Enterprise" | "Enterprise multi-session" => EditionClass::Enterprise,
        _ => EditionClass::Unknown,
    }
}

fn days(d: (i64, u32, u32)) -> i64 {
    fmt::days_from_civil(d.0, d.1, d.2)
}

/// Windows 11: unterstützt laut Tabelle? `today` = Tage seit 1970.
pub fn eval_win11_support(build: u32, edition: &str, today: i64) -> Finding {
    let id = "win-support";
    let title = "Windows-Version unterstützt";
    let class = edition_class(edition);
    if class == EditionClass::Ltsc {
        return Finding::unknown(id, G, title, format!("{edition} hat einen eigenen, längeren Lebenszyklus – Sys-Conf bewertet ihn bewusst nicht."));
    }
    let Some(rel) = WIN11_RELEASES.iter().find(|r| r.build == build) else {
        let min = WIN11_RELEASES.iter().map(|r| r.build).min().unwrap_or(0);
        let guess = if build < min { "älter als alle Versionen darin" } else { "vermutlich neuer" };
        return Finding::unknown(
            id,
            G,
            title,
            format!("Build {build} steht nicht in der Tabelle von Sys-Conf (Stand {TABLE_AS_OF}) – {guess}. Supportende bitte bei Microsoft nachsehen."),
        );
    };
    let end = match class {
        EditionClass::Consumer => rel.consumer_end,
        EditionClass::Enterprise => rel.enterprise_end,
        _ => {
            return Finding::unknown(id, G, title, format!("Für die Edition „{edition}“ kennt Sys-Conf das Supportende nicht."));
        }
    };
    let name = format!("Windows 11 {} ({edition})", rel.name);
    let end = match end {
        End::Date(y, m, d) => (y, m, d),
        End::Ended => {
            return Finding::new(id, G, title, Status::Problem, format!("{name} – Support beendet"), "Diese Version bekommt laut Microsoft keine Sicherheitsupdates mehr.")
                .steps(&[
                    "Windows Update öffnen und das Funktionsupdate auf die aktuelle Version installieren.",
                    "Erscheint kein Angebot: Gerät auf Kompatibilität prüfen (lassen).",
                    super::IT_HINT,
                ])
                .open("windowsupdate");
        }
    };
    let left = days(end) - today;
    let end_txt = fmt::date_days(days(end));
    if left < 0 {
        Finding::new(id, G, title, Status::Problem, format!("{name} – Support endete am {end_txt}"), "Diese Version bekommt keine Sicherheitsupdates mehr.")
            .steps(&[
                "Windows Update öffnen und das Funktionsupdate auf die aktuelle Version installieren.",
                "Erscheint kein Angebot: Gerät auf Kompatibilität prüfen (lassen).",
                super::IT_HINT,
            ])
            .open("windowsupdate")
    } else if left < SUPPORT_SOON_DAYS {
        Finding::new(
            id,
            G,
            title,
            Status::Hint,
            format!("{name} – Support endet am {end_txt}"),
            format!("Noch {} bis zum Ende der Sicherheitsupdates für diese Version.", fmt::count(left as u64, "Tag", "Tage")),
        )
        .steps(&["Das Funktionsupdate auf die aktuelle Version bald einplanen (Windows Update).", super::IT_HINT])
        .open("windowsupdate")
    } else {
        Finding::new(id, G, title, Status::Good, format!("{name} – unterstützt bis {end_txt}"), format!("Laut Tabelle (Stand {TABLE_AS_OF}) bekommt diese Version noch Sicherheitsupdates."))
    }
}

/// Windows 10: Support ist beendet; Updates kommen nur noch über ESU (lokal nicht sicher erkennbar).
/// `last_update_days` = Tage seit dem letzten kumulativen Update, `esu` = ESU-Lizenz (Firmen) erkannt.
pub fn eval_win10_support(build: u32, edition: &str, last_update_days: Option<i64>, esu: Option<bool>) -> Finding {
    let id = "win-support";
    let title = "Windows-Version unterstützt";
    if edition_class(edition) == EditionClass::Ltsc {
        return Finding::unknown(id, G, title, format!("{edition} hat einen eigenen, längeren Lebenszyklus – Sys-Conf bewertet ihn bewusst nicht."));
    }
    let end_txt = fmt::date_days(days(WIN10_END));
    if build != WIN10_BUILD {
        return Finding::new(id, G, title, Status::Problem, format!("Windows 10 (Build {build}) – Support beendet"), "Diese Windows-10-Version bekommt seit Langem keine Updates mehr.")
            .steps(&["Auf Windows 11 wechseln (Windows-11-Bereitschaft unten beachten) oder Gerät ersetzen.", super::IT_HINT])
            .open("windowsupdate");
    }
    let esu_txt = match esu {
        Some(true) => " Eine Firmen-ESU-Lizenz ist installiert.",
        _ => "",
    };
    let consumer_end = fmt::date_days(days(WIN10_CONSUMER_ESU_END));
    let recent = last_update_days.is_some_and(|d| d <= WIN10_ESU_MAX_DAYS);
    let steps: &[&str] = &[
        "Wechsel auf Windows 11 planen (Windows-11-Bereitschaft unten).",
        "Bis dahin: Erweiterte Sicherheitsupdates (ESU) nutzen – privat über Windows Update, in Firmen über die IT (Business-ESU).",
        super::IT_HINT,
    ];
    if recent {
        Finding::new(
            id,
            G,
            title,
            Status::Hint,
            format!("Windows 10 22H2 – Support endete am {end_txt}"),
            format!("Das Gerät hat in den letzten {WIN10_ESU_MAX_DAYS} Tagen noch ein Sicherheitsupdate bekommen – vermutlich über ESU (privat längstens bis {consumer_end}). Ob und wie lange ESU gilt, kann Sys-Conf nicht sicher sagen.{esu_txt}"),
        )
        .steps(steps)
        .open("windowsupdate")
    } else {
        Finding::new(
            id,
            G,
            title,
            Status::Problem,
            format!("Windows 10 22H2 – Support endete am {end_txt}"),
            format!("Seit über {WIN10_ESU_MAX_DAYS} Tagen kam kein Sicherheitsupdate mehr – das Gerät ist vermutlich nicht für ESU angemeldet.{esu_txt}"),
        )
        .steps(steps)
        .open("windowsupdate")
    }
}

// ---------------------------------------------------------------------------
// Letztes Update (CBS)
// ---------------------------------------------------------------------------

/// Ein Eintrag der CBS-Paketliste.
#[derive(Debug, Clone, PartialEq)]
pub struct CbsPackage {
    pub name: String,
    pub state: Option<u32>,
    /// FILETIME (100 ns seit 1601)
    pub install_time: Option<u64>,
}

/// CBS-Zustand „installiert“ (CbsInstallState: Installed = 0x70).
pub const CBS_INSTALLED: u32 = 0x70;
const FILETIME_UNIX_DIFF_SECS: i64 = 11_644_473_600;

pub fn filetime_to_unix(ft: u64) -> Option<i64> {
    let secs = (ft / 10_000_000) as i64 - FILETIME_UNIX_DIFF_SECS;
    // plausibel: nach 2015 (Windows 10) und vor 2100
    (1_420_000_000..4_102_444_800).contains(&secs).then_some(secs)
}

/// Kumulatives Update = Paketname beginnt mit „Package_for_RollupFix“. Treiber, Defender-
/// Signaturen, .NET, Sprachpakete & Co. haben andere Namen und zählen damit nicht.
pub fn is_cumulative(name: &str) -> bool {
    name.get(..21).is_some_and(|p| p.eq_ignore_ascii_case("Package_for_RollupFix"))
}

/// Jüngstes installiertes kumulatives Update (Unix-Sekunden).
pub fn latest_cumulative(pkgs: &[CbsPackage]) -> Option<i64> {
    pkgs.iter()
        .filter(|p| is_cumulative(&p.name) && p.state == Some(CBS_INSTALLED))
        .filter_map(|p| p.install_time.and_then(filetime_to_unix))
        .max()
}

pub fn eval_last_update(last: Option<i64>, now: i64) -> Finding {
    let id = "win-update";
    let title = "Letztes Windows-Update";
    let Some(t) = last else {
        return Finding::unknown(id, G, title, "Im lokalen Updateverlauf wurde kein installiertes kumulatives Update gefunden.").open("updatehistory");
    };
    let age = ((now - t) / 86_400).max(0);
    let value = format!("vor {} ({})", fmt::count(age as u64, "Tag", "Tagen"), fmt::date(t));
    let what = "Gezählt wird das letzte monatliche kumulative Update (enthält die Sicherheitsupdates); Virenschutz-Signaturen und Treiber zählen nicht.";
    if age < UPDATE_HINT_DAYS {
        return Finding::new(id, G, title, Status::Good, value, format!("Windows ist auf einem aktuellen Stand. {what}"));
    }
    let problem = age >= UPDATE_PROBLEM_DAYS;
    Finding::new(
        id,
        G,
        title,
        if problem { Status::Problem } else { Status::Hint },
        value,
        format!("{} {what}", if problem { "Seit Monaten kein Sicherheitsupdate – Sicherheitslücken bleiben offen." } else { "Das letzte Sicherheitsupdate ist über einen Monat alt." }),
    )
    .steps(&[
        "Windows Update öffnen und nach Updates suchen.",
        "Hängen Updates: Gerät neu starten und erneut versuchen; Fehlercode notieren.",
        "Auf Firmengeräten verteilt oft die IT die Updates – dann dort melden.",
    ])
    .open("windowsupdate")
}

// ---------------------------------------------------------------------------
// Neustart, Laufzeit, Aktivierung
// ---------------------------------------------------------------------------

pub fn eval_reboot(cbs: bool, wu: bool) -> Finding {
    let id = "reboot";
    let title = "Neustart ausstehend";
    if !cbs && !wu {
        return Finding::new(id, G, title, Status::Good, "nein", "Windows wartet auf keinen Neustart.");
    }
    let src = match (cbs, wu) {
        (true, true) => "Windows Update und Komponenten-Wartung",
        (false, true) => "Windows Update",
        _ => "Komponenten-Wartung (Updates/Features)",
    };
    Finding::new(id, G, title, Status::Hint, format!("ja ({src})"), "Installierte Updates werden erst nach einem Neustart wirksam.")
        .steps(&["Arbeit speichern und das Gerät neu starten (Start → Ein/Aus → Neu starten)."])
}

pub fn eval_uptime(secs: u64, fast_startup: Option<bool>) -> Finding {
    let id = "uptime";
    let title = "Laufzeit seit dem letzten Start";
    let d = secs / 86_400;
    let h = (secs % 86_400) / 3600;
    let value = if d == 0 { fmt::count(h, "Stunde", "Stunden") } else { format!("{}, {}", fmt::count(d, "Tag", "Tage"), fmt::count(h, "Stunde", "Stunden")) };
    if d < UPTIME_HINT_DAYS {
        return Finding::new(id, G, title, Status::Good, value, "Das Gerät wurde vor Kurzem neu gestartet.");
    }
    let fast = if fast_startup == Some(true) {
        " Achtung: Der Schnellstart ist aktiv – „Herunterfahren“ setzt die Laufzeit nicht zurück, nur „Neu starten“."
    } else {
        ""
    };
    Finding::new(id, G, title, Status::Hint, value, format!("Lange ohne Neustart: Updates bleiben liegen, Speicher und Treiber werden träge.{fast}"))
        .steps(&["Gerät neu starten (Start → Ein/Aus → Neu starten – nicht „Herunterfahren“)."])
}

pub fn eval_activation(status: &Val<String>) -> Finding {
    let id = "activation";
    let title = "Aktivierung";
    match status {
        Val::Ok { v } if v == "activated" => Finding::new(id, G, title, Status::Good, "aktiviert", "Windows ist aktiviert."),
        Val::Ok { v } => {
            let value = match v.as_str() {
                "grace" => "nicht aktiviert (Kulanzzeit)",
                "notification" => "nicht aktiviert (Benachrichtigung)",
                _ => "nicht aktiviert",
            };
            Finding::new(id, G, title, Status::Hint, value, "Ohne Aktivierung sind Einstellungen eingeschränkt und Windows erinnert dauernd daran.")
                .steps(&["Aktivierung öffnen und den Status lesen (dort steht auch die Ursache).", "Auf Firmengeräten: IT melden (Lizenz über KMS/Microsoft 365)."])
                .open("activation")
        }
        Val::Na { why } => Finding::unknown(id, G, title, why.clone()),
        _ => Finding::unknown(id, G, title, "Der Aktivierungsstatus konnte nicht ermittelt werden."),
    }
}

// ---------------------------------------------------------------------------
// Geräte-Manager
// ---------------------------------------------------------------------------

/// Deaktiviertes Gerät (CM_PROB_DISABLED) – wird nur aufgelistet, nicht bewertet.
pub const CODE_DISABLED: u32 = 22;

/// Deutsche Kurztexte für häufige Problemcodes (Microsoft: „Fehlercodes im Geräte-Manager“).
pub fn problem_text(code: u32) -> String {
    let t = match code {
        1 => "nicht richtig konfiguriert",
        3 => "Treiber beschädigt oder zu wenig Speicher",
        10 => "Gerät kann nicht gestartet werden",
        12 => "nicht genug freie Ressourcen",
        14 => "Neustart erforderlich",
        18 => "Treiber neu installieren",
        19 => "Konfiguration in der Registry beschädigt",
        21 => "wird gerade entfernt",
        22 => "deaktiviert",
        24 => "nicht vorhanden oder funktioniert nicht",
        28 => "Treiber nicht installiert",
        29 => "in der Firmware deaktiviert",
        31 => "Treiber konnte nicht geladen werden",
        32 => "Treiberdienst deaktiviert",
        37 => "Treiber konnte nicht gestartet werden",
        38 => "alter Treiber noch im Speicher (Neustart nötig)",
        39 => "Treiber beschädigt oder fehlt",
        40 => "Dienst-Eintrag in der Registry ungültig",
        41 => "Treiber geladen, Gerät nicht gefunden",
        43 => "Gerät hat einen Fehler gemeldet und wurde angehalten",
        47 => "zum sicheren Entfernen vorbereitet",
        48 => "Treiber blockiert (bekanntes Kompatibilitätsproblem)",
        52 => "Treibersignatur nicht überprüfbar",
        _ => return format!("Problemcode {code}"),
    };
    t.to_string()
}

pub fn eval_devices(devs: &[(String, u32)]) -> Finding {
    let id = "devices";
    let title = "Geräte-Manager";
    let (disabled, broken): (Vec<_>, Vec<_>) = devs.iter().partition(|(_, c)| *c == CODE_DISABLED);
    let line = |(n, c): &&(String, u32)| format!("{n} – Code {c}: {}", problem_text(*c));
    let mut details: Vec<String> = broken.iter().map(line).collect();
    details.extend(disabled.iter().map(line));
    details.truncate(40);
    if broken.is_empty() {
        let value = if disabled.is_empty() { "keine Fehler".to_string() } else { format!("keine Fehler · {} deaktiviert", disabled.len()) };
        let explain = if disabled.is_empty() { "Alle Geräte melden einen normalen Zustand." } else { "Kein Gerät meldet einen Fehler. Deaktivierte Geräte sind absichtlich aus und werden nur aufgelistet." };
        return Finding::new(id, G, title, Status::Good, value, explain).details(details);
    }
    let n = broken.len();
    Finding::new(
        id,
        G,
        title,
        Status::Hint,
        format!("{} mit Fehler", fmt::count(n as u64, "Gerät", "Geräte")),
        "Im Geräte-Manager steht bei diesen Geräten ein Warnzeichen – sie funktionieren nicht oder nur eingeschränkt.",
    )
    .details(details)
    .steps(&[
        "Geräte-Manager öffnen und das Gerät mit dem Warnzeichen doppelklicken (Gerätestatus lesen).",
        "Treiber vom Gerätehersteller oder über Windows Update → Erweiterte Optionen → Optionale Updates installieren.",
        "Bei Code 10/43: Gerät neu anschliessen bzw. PC neu starten.",
    ])
    .open("devmgmt")
}

pub fn eval_gpu_driver(gpus: &[(String, bool)]) -> Finding {
    let id = "gpu-driver";
    let title = "Grafiktreiber";
    if gpus.is_empty() {
        return Finding::unknown(id, G, title, "Windows meldet keinen Grafikadapter.");
    }
    let basic: Vec<&str> = gpus.iter().filter(|(_, b)| *b).map(|(n, _)| n.as_str()).collect();
    if basic.is_empty() {
        let names: Vec<&str> = gpus.iter().map(|(n, _)| n.as_str()).collect();
        return Finding::new(id, G, title, Status::Good, "Herstellertreiber aktiv", format!("Grafik: {}.", names.join(", ")));
    }
    Finding::new(
        id,
        G,
        title,
        Status::Hint,
        "nur Microsoft-Basistreiber",
        "Ohne Herstellertreiber laufen Grafik und Bildschirme langsam, oft mit falscher Auflösung und ohne Helligkeitsregelung.",
    )
    .steps(&[
        "Windows Update → Erweiterte Optionen → Optionale Updates → Treiber installieren.",
        "Sonst: Grafiktreiber von der Support-Seite des Geräteherstellers (bzw. Intel/AMD/NVIDIA) laden.",
    ])
    .open("devmgmt")
}

// ---------------------------------------------------------------------------
// Abstürze
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrashEvent {
    /// Unix-Sekunden
    pub time: i64,
    /// 41 (Kernel-Power), 6008 (EventLog), 1001 (BugCheck)
    pub event_id: u32,
}

/// Einträge zu Abstürzen zusammenfassen: alles innerhalb `CRASH_CLUSTER_SECS` nach dem ersten
/// Eintrag eines Absturzes zählt zum selben. Ergebnis: (Zeitpunkt, war Bluescreen) je Absturz.
pub fn cluster_crashes(events: &[CrashEvent]) -> Vec<(i64, bool)> {
    let mut sorted = events.to_vec();
    sorted.sort_by_key(|e| e.time);
    let mut out: Vec<(i64, bool)> = Vec::new();
    let mut start = i64::MIN;
    for e in sorted {
        let bug = e.event_id == 1001;
        match out.last_mut() {
            Some(last) if e.time - start <= CRASH_CLUSTER_SECS => last.1 |= bug,
            _ => {
                start = e.time;
                out.push((e.time, bug));
            }
        }
    }
    out
}

pub fn eval_crashes(events: &[CrashEvent]) -> Finding {
    let id = "crashes";
    let title = "Abstürze (30 Tage)";
    let crashes = cluster_crashes(events);
    let n = crashes.len();
    if n < CRASH_HINT {
        return Finding::new(id, G, title, Status::Good, "keine", "In den letzten 30 Tagen wurde Windows nie unerwartet beendet.");
    }
    let last = crashes.last().map(|c| fmt::date(c.0)).unwrap_or_default();
    let blue = crashes.iter().filter(|c| c.1).count();
    let blue_txt = if blue > 0 { format!(", davon {} mit Bluescreen", blue) } else { String::new() };
    Finding::new(
        id,
        G,
        title,
        if n >= CRASH_PROBLEM { Status::Problem } else { Status::Hint },
        format!("{}{blue_txt} (zuletzt {last})", fmt::count(n as u64, "Absturz", "Abstürze")),
        "Windows wurde unerwartet beendet – durch einen Absturz, einen Bluescreen oder hartes Ausschalten (Akku leer, Stecker gezogen, Ein-Knopf lange gedrückt); im Protokoll sieht das gleich aus.",
    )
    .details(crashes.iter().map(|c| format!("{}{}", fmt::date(c.0), if c.1 { " – Bluescreen" } else { "" })).collect())
    .steps(&[
        "Ereignisanzeige → Windows-Protokolle → System: nach „Kernel-Power 41“ und „BugCheck“ suchen.",
        "Bei Bluescreens: Treiber und BIOS aktualisieren (lassen).",
        "Häufen sich die Abstürze: Kühlung (Kühlungs-Check unten), Arbeitsspeicher und Netzteil prüfen lassen.",
    ])
    .open("eventvwr")
}

// ---------------------------------------------------------------------------
// Jobs
// ---------------------------------------------------------------------------

fn today_days() -> i64 {
    fmt::now_unix().div_euclid(86_400)
}

pub fn support() -> Vec<Finding> {
    let v = crate::winver::get_windows_version();
    if v.major != 10 {
        return vec![Finding::unknown("win-support", G, "Windows-Version unterstützt", "Diese Windows-Version kennt Sys-Conf nicht.")];
    }
    if v.is_win11 {
        vec![eval_win11_support(v.build, &v.edition, today_days())]
    } else {
        let last = sys::cbs_packages().ok().and_then(|p| latest_cumulative(&p));
        let age = last.map(|t| (fmt::now_unix() - t) / 86_400);
        vec![eval_win10_support(v.build, &v.edition, age, sys::esu_licensed())]
    }
}

pub fn last_update() -> Vec<Finding> {
    match sys::cbs_packages() {
        Ok(p) => vec![eval_last_update(latest_cumulative(&p), fmt::now_unix())],
        Err(e) => vec![Finding::unknown("win-update", G, "Letztes Windows-Update", e)],
    }
}

/// Neustart ausstehend? (CBS, Windows Update) – auch für das Modul Einrichten (Etappe 5).
pub fn reboot_flags() -> (bool, bool) {
    sys::reboot_flags()
}

pub fn reboot_pending() -> Vec<Finding> {
    let (cbs, wu) = sys::reboot_flags();
    vec![eval_reboot(cbs, wu)]
}

pub fn uptime() -> Vec<Finding> {
    match crate::sysinfo::imp::uptime_sec() {
        Val::Ok { v } => vec![eval_uptime(v, crate::sysinfo::imp::fast_startup())],
        _ => vec![Finding::unknown("uptime", G, "Laufzeit seit dem letzten Start", "Windows meldet die Laufzeit nicht.")],
    }
}

pub fn activation() -> Vec<Finding> {
    vec![eval_activation(&crate::sysinfo::imp::activation().0)]
}

pub fn devices() -> Vec<Finding> {
    match sys::problem_devices() {
        Ok(d) => vec![eval_devices(&d)],
        Err(e) => vec![Finding::unknown("devices", G, "Geräte-Manager", e)],
    }
}

pub fn gpu_driver() -> Vec<Finding> {
    match crate::hwinfo::imp::gpus() {
        Ok(g) => vec![eval_gpu_driver(&g.iter().map(|x| (x.name.clone(), x.basic_driver)).collect::<Vec<_>>())],
        Err(e) => vec![Finding::unknown("gpu-driver", G, "Grafiktreiber", e)],
    }
}

pub fn crashes() -> Vec<Finding> {
    match sys::crash_events() {
        Ok(e) => vec![eval_crashes(&e)],
        Err(e) => vec![Finding::unknown("crashes", G, "Abstürze (30 Tage)", e)],
    }
}

// ---------------------------------------------------------------------------
// Windows: Sammeln
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod sys {
    use super::{CbsPackage, CrashEvent};
    use crate::winreg::{RegKey, Root};
    use crate::winutil::{from_wide, wide};
    use std::ffi::c_void;

    const CBS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing";

    pub fn cbs_packages() -> Result<Vec<CbsPackage>, String> {
        let root = RegKey::open(Root::LocalMachine, &format!(r"{CBS}\Packages")).map_err(|_| "Die Paketliste von Windows ist nicht lesbar.".to_string())?;
        // Nur passende Namen öffnen (die Liste hat oft > 10 000 Einträge)
        let names = root.subkeys_matching(super::is_cumulative, 200_000);
        Ok(names
            .into_iter()
            .take(500)
            .filter_map(|n| {
                let k = root.sub(&n).ok()?;
                let hi = k.number("InstallTimeHigh");
                let lo = k.number("InstallTimeLow");
                let install_time = match (hi, lo) {
                    (Some(h), Some(l)) => Some(((h & 0xFFFF_FFFF) << 32) | (l & 0xFFFF_FFFF)),
                    _ => None,
                };
                Some(CbsPackage { state: k.number("CurrentState").map(|v| v as u32), install_time, name: n })
            })
            .collect())
    }

    pub fn reboot_flags() -> (bool, bool) {
        let exists = |p: &str| RegKey::open(Root::LocalMachine, p).is_ok();
        (
            exists(&format!(r"{CBS}\RebootPending")),
            exists(r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired"),
        )
    }

    /// Firmen-ESU-Lizenz für Windows 10 installiert und lizenziert? (Aktivierungs-IDs von
    /// Microsoft für ESU Jahr 1–3.) Privat-ESU lässt sich so nicht erkennen.
    pub fn esu_licensed() -> Option<bool> {
        const ESU: [u128; 3] = [0xf520e45e_7413_4a34_a497_d2765967d094, 0x1043add5_23b1_4afb_9a0f_64343c8f3f8d, 0x83d49986_add3_41d7_ba33_87c7bfb5c0fb];
        let mut any = false;
        for sku in ESU {
            match crate::sysinfo::imp::sku_licensed(sku) {
                Some(true) => return Some(true),
                Some(false) => any = true,
                None => {}
            }
        }
        any.then_some(false)
    }

    pub fn problem_devices() -> Result<Vec<(String, u32)>, String> {
        use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
            CM_Get_DevNode_Status, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW,
            CR_SUCCESS, DIGCF_ALLCLASSES, DIGCF_PRESENT, DN_HAS_PROBLEM, HDEVINFO, SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
        };
        // SAFETY: alle vorhandenen Geräte; Liste wird über Set freigegeben.
        let set = unsafe { SetupDiGetClassDevsW(std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_ALLCLASSES) };
        if set == 0 || set == -1 {
            return Err("Die Geräteliste ist nicht lesbar.".into());
        }
        struct Set(HDEVINFO);
        impl Drop for Set {
            fn drop(&mut self) {
                // SAFETY: Liste stammt von SetupDiGetClassDevsW.
                unsafe { SetupDiDestroyDeviceInfoList(self.0) };
            }
        }
        let set = Set(set);
        let prop = |data: &SP_DEVINFO_DATA, which: u32| -> Option<String> {
            let mut buf = [0u16; 512];
            let mut needed = 0u32;
            // SAFETY: Puffer mit angegebener Grösse in Bytes.
            let ok = unsafe {
                SetupDiGetDeviceRegistryPropertyW(set.0, data, which, std::ptr::null_mut(), buf.as_mut_ptr() as *mut u8, (buf.len() * 2) as u32, &mut needed)
            } != 0;
            ok.then(|| from_wide(&buf)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        };
        let mut out = Vec::new();
        for i in 0..5000u32 {
            // SAFETY: cbSize gesetzt, Rest genullt.
            let mut data: SP_DEVINFO_DATA = unsafe { std::mem::zeroed() };
            data.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            // SAFETY: data korrekt initialisiert.
            if unsafe { SetupDiEnumDeviceInfo(set.0, i, &mut data) } == 0 {
                break;
            }
            let (mut status, mut problem) = (0u32, 0u32);
            // SAFETY: DevInst stammt aus der Liste, Ausgaben werden beschrieben.
            if unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, data.DevInst, 0) } != CR_SUCCESS {
                continue;
            }
            if status & DN_HAS_PROBLEM == 0 || problem == 0 {
                continue;
            }
            let name = prop(&data, SPDRP_FRIENDLYNAME).or_else(|| prop(&data, SPDRP_DEVICEDESC)).unwrap_or_else(|| "Unbekanntes Gerät".into());
            out.push((name, problem));
            if out.len() >= 100 {
                break;
            }
        }
        Ok(out)
    }

    /// Ereignisse zu Abstürzen der letzten 30 Tage aus dem Protokoll „System“.
    pub fn crash_events() -> Result<Vec<CrashEvent>, String> {
        use windows_sys::Win32::System::EventLog::{
            EvtClose, EvtCreateRenderContext, EvtNext, EvtQuery, EvtQueryChannelPath, EvtRender, EvtRenderContextSystem, EvtRenderEventValues,
            EvtVarTypeFileTime, EvtVarTypeUInt16,
        };
        struct H(isize);
        impl Drop for H {
            fn drop(&mut self) {
                if self.0 != 0 {
                    // SAFETY: Handle stammt von der Evt-API, genau einmal geschlossen.
                    unsafe { EvtClose(self.0) };
                }
            }
        }
        // Feste Abfrage (keine Benutzereingaben). 2592000000 ms = 30 Tage.
        let query = wide(
            "*[System[((Provider[@Name='Microsoft-Windows-Kernel-Power'] and EventID=41) \
             or (Provider[@Name='EventLog'] and EventID=6008) \
             or (Provider[@Name='Microsoft-Windows-WER-SystemErrorReporting'] and EventID=1001)) \
             and TimeCreated[timediff(@SystemTime) <= 2592000000]]]",
        );
        let channel = wide("System");
        // SAFETY: Strings nullterminiert; Handle wird über H geschlossen.
        let q = H(unsafe { EvtQuery(0, channel.as_ptr(), query.as_ptr(), EvtQueryChannelPath) });
        if q.0 == 0 {
            return Err("Das Ereignisprotokoll „System“ ist nicht lesbar.".into());
        }
        // SAFETY: Systemwerte-Kontext ohne Pfade.
        let ctx = H(unsafe { EvtCreateRenderContext(0, std::ptr::null(), EvtRenderContextSystem) });
        if ctx.0 == 0 {
            return Err("Das Ereignisprotokoll lässt sich nicht auswerten.".into());
        }
        // Index in EVT_SYSTEM_PROPERTY_ID: EventID = 2, TimeCreated = 8; EVT_VARIANT = 16 Byte
        // (Wert 8 Byte, Count u32 @8, Type u32 @12).
        const EVENT_ID: usize = 2;
        const TIME_CREATED: usize = 8;
        let mut out = Vec::new();
        let mut buf = vec![0u64; 512]; // 4 KB, 8-Byte-ausgerichtet
        'outer: for _ in 0..50 {
            let mut events = [0isize; 32];
            let mut got = 0u32;
            // SAFETY: events hat Platz für 32 Handles; 2 s Zeitlimit.
            if unsafe { EvtNext(q.0, events.len() as u32, events.as_mut_ptr(), 2000, 0, &mut got) } == 0 {
                break;
            }
            for &e in &events[..(got as usize).min(events.len())] {
                let e = H(e);
                let (mut used, mut count) = (0u32, 0u32);
                // SAFETY: buf ist (len × 8) Bytes gross.
                let ok = unsafe { EvtRender(ctx.0, e.0, EvtRenderEventValues, (buf.len() * 8) as u32, buf.as_mut_ptr() as *mut c_void, &mut used, &mut count) } != 0;
                if !ok || (count as usize) <= TIME_CREATED {
                    continue;
                }
                let bytes: &[u8] = // SAFETY: buf lebt, Länge in Bytes korrekt.
                    unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, buf.len() * 8) };
                let var = |i: usize| -> Option<(u64, u32)> {
                    let o = i * 16;
                    let v = u64::from_le_bytes(bytes.get(o..o + 8)?.try_into().ok()?);
                    let t = u32::from_le_bytes(bytes.get(o + 12..o + 16)?.try_into().ok()?);
                    Some((v, t))
                };
                let id = match var(EVENT_ID) {
                    Some((v, t)) if t == EvtVarTypeUInt16 as u32 => (v & 0xFFFF) as u32,
                    _ => continue,
                };
                let time = match var(TIME_CREATED) {
                    Some((v, t)) if t == EvtVarTypeFileTime as u32 => super::filetime_to_unix(v),
                    _ => None,
                };
                if let Some(time) = time {
                    out.push(CrashEvent { time, event_id: id });
                }
                if out.len() >= 1000 {
                    break 'outer;
                }
            }
        }
        Ok(out)
    }
}

#[cfg(not(windows))]
mod sys {
    use super::{CbsPackage, CrashEvent};
    const ONLY: &str = "Nur unter Windows verfügbar.";
    pub fn cbs_packages() -> Result<Vec<CbsPackage>, String> {
        Err(ONLY.into())
    }
    pub fn reboot_flags() -> (bool, bool) {
        (false, false)
    }
    pub fn esu_licensed() -> Option<bool> {
        None
    }
    pub fn problem_devices() -> Result<Vec<(String, u32)>, String> {
        Err(ONLY.into())
    }
    pub fn crash_events() -> Result<Vec<CrashEvent>, String> {
        Err(ONLY.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i64, m: u32, d: u32) -> i64 {
        fmt::days_from_civil(y, m, d)
    }

    #[test]
    fn edition_klassen() {
        assert_eq!(edition_class("Pro"), EditionClass::Consumer);
        assert_eq!(edition_class("Home"), EditionClass::Consumer);
        assert_eq!(edition_class("Enterprise"), EditionClass::Enterprise);
        assert_eq!(edition_class("Education"), EditionClass::Enterprise);
        assert_eq!(edition_class("Enterprise LTSC"), EditionClass::Ltsc);
        assert_eq!(edition_class("IoT Enterprise LTSC"), EditionClass::Ltsc);
        assert_eq!(edition_class("Enterprise multi-session"), EditionClass::Enterprise);
        assert_eq!(edition_class("ServerRdsh"), EditionClass::Unknown, "Rohwert ohne Übersetzung");
        assert_eq!(edition_class("SE"), EditionClass::Unknown);
    }

    #[test]
    fn tabelle_sauber() {
        for (i, r) in WIN11_RELEASES.iter().enumerate() {
            assert!(WIN11_RELEASES[..i].iter().all(|o| o.build != r.build));
            match (r.consumer_end, r.enterprise_end) {
                (End::Date(a, b, c), End::Date(x, y, z)) => assert!(days((x, y, z)) > days((a, b, c)), "{}: Enterprise länger", r.name),
                // Enterprise schon abgelaufen, Home/Pro noch nicht – unmöglich
                (End::Date(..), End::Ended) => panic!("{}: Enterprise endet nie vor Home/Pro", r.name),
                _ => {}
            }
        }
    }

    #[test]
    fn win11_abgelaufen_bald_gut() {
        // 24H2 Home/Pro endet am 13.10.2026
        let s = |b, e, t| eval_win11_support(b, e, t).status;
        assert_eq!(s(26100, "Pro", day(2026, 10, 14)), Status::Problem);
        assert_eq!(s(26100, "Pro", day(2026, 10, 13)), Status::Hint, "am letzten Tag noch nicht abgelaufen");
        assert_eq!(s(26100, "Pro", day(2026, 10, 13) - 89), Status::Hint);
        assert_eq!(s(26100, "Pro", day(2026, 10, 13) - 90), Status::Good, "genau 90 Tage vorher noch gut");
        // Enterprise/Education gleiche Version: bis 12.10.2027 – nie mit dem Home/Pro-Datum prüfen
        assert_eq!(s(26100, "Enterprise", day(2026, 12, 7)), Status::Good);
        assert_eq!(s(26100, "Education", day(2026, 12, 7)), Status::Good);
        assert_eq!(s(26100, "Enterprise multi-session", day(2026, 12, 7)), Status::Good);
        assert!(eval_win11_support(26100, "Education", day(2026, 12, 7)).value.contains("12.10.2027"));
        assert_eq!(s(26100, "Education", day(2027, 10, 13)), Status::Problem);
        // 25H2: Home/Pro bis 12.10.2027, Enterprise bis 10.10.2028
        assert_eq!(s(26200, "Pro", day(2027, 10, 12)), Status::Hint);
        assert_eq!(s(26200, "Pro", day(2027, 10, 13)), Status::Problem);
        assert_eq!(s(26200, "Enterprise", day(2027, 10, 13)), Status::Good);
        assert_eq!(s(26200, "Enterprise", day(2028, 10, 11)), Status::Problem);
        // 26H2: Home/Pro bis 10.10.2028, Enterprise bis 09.10.2029
        assert_eq!(s(26300, "Pro", day(2026, 12, 7)), Status::Good);
        assert_eq!(s(26300, "Pro", day(2028, 10, 11)), Status::Problem);
        assert_eq!(s(26300, "Education", day(2029, 10, 9)), Status::Hint);
        assert_eq!(s(26300, "Education", day(2029, 10, 10)), Status::Problem);
        // 26H1 (neue Geräte): Home/Pro bis 14.03.2028
        assert_eq!(s(28000, "Home", day(2028, 3, 1)), Status::Hint);
        assert_eq!(s(28000, "Enterprise", day(2028, 3, 15)), Status::Good);
        // 23H2/22H2: nur „End of updates“ ohne Datum → abgelaufen, aber ohne erfundenes Datum
        let f = eval_win11_support(22631, "Home", day(2026, 12, 7));
        assert_eq!(f.status, Status::Problem);
        assert!(f.value.contains("Support beendet"));
        assert_eq!(s(22631, "Enterprise", day(2026, 12, 7)), Status::Problem);
        assert_eq!(s(22621, "Pro", day(2026, 12, 7)), Status::Problem);
    }

    #[test]
    fn ltsc_und_unbekannte_builds_nie_abgelaufen() {
        let f = eval_win11_support(26100, "Enterprise LTSC", day(2040, 1, 1));
        assert_eq!(f.status, Status::Unknown);
        assert!(f.explain.contains("LTSC"));
        assert_eq!(eval_win11_support(26100, "IoT Enterprise LTSC", day(2040, 1, 1)).status, Status::Unknown);
        let n = eval_win11_support(29999, "Pro", day(2040, 1, 1));
        assert_eq!(n.status, Status::Unknown, "neuer Build ist nie „abgelaufen“");
        assert!(n.explain.contains(TABLE_AS_OF));
        assert!(n.explain.contains("neuer"));
        // 21H2 steht nicht auf der Microsoft-Seite → nicht prüfbar statt geraten
        let old = eval_win11_support(22000, "Pro", day(2026, 12, 7));
        assert_eq!(old.status, Status::Unknown);
        assert!(old.explain.contains("älter"));
        assert_eq!(eval_win11_support(26100, "SE", day(2026, 1, 1)).status, Status::Unknown);
        assert_eq!(eval_win10_support(19044, "Enterprise LTSC", None, None).status, Status::Unknown);
    }

    #[test]
    fn windows10_esu_regel() {
        assert_eq!(eval_win10_support(19045, "Pro", Some(45), None).status, Status::Hint);
        assert_eq!(eval_win10_support(19045, "Pro", Some(46), None).status, Status::Problem);
        assert_eq!(eval_win10_support(19045, "Pro", None, None).status, Status::Problem);
        assert_eq!(eval_win10_support(19044, "Pro", Some(1), None).status, Status::Problem, "älteres Win 10");
        let f = eval_win10_support(19045, "Enterprise", Some(10), Some(true));
        assert!(f.explain.contains("ESU-Lizenz"));
        assert!(f.explain.contains("nicht sicher"), "ehrlich, was Sys-Conf nicht weiss");
    }

    fn ft(unix: i64) -> u64 {
        ((unix + FILETIME_UNIX_DIFF_SECS) as u64) * 10_000_000
    }

    #[test]
    fn update_verlauf_filter() {
        let p = |n: &str, s: u32, t: i64| CbsPackage { name: n.into(), state: Some(s), install_time: Some(ft(t)) };
        let pkgs = vec![
            p("Package_for_RollupFix~31bf3856ad364e35~amd64~~26100.2605.1.12", CBS_INSTALLED, 1_790_000_000),
            p("Package_for_RollupFix~31bf3856ad364e35~amd64~~26100.2894.1.4", CBS_INSTALLED, 1_795_000_000),
            // ersetzt (nicht installiert) – zählt nicht, auch wenn jünger
            p("Package_for_RollupFix~31bf3856ad364e35~amd64~~26100.3000.1.1", 0x50, 1_796_000_000),
            // Defender, Treiber, .NET – zählen nie
            p("Package_for_KB2267602~31bf3856ad364e35~amd64~~1.401.0.0", CBS_INSTALLED, 1_796_100_000),
            p("Windows-Defender-Client-Package~31bf3856ad364e35~amd64~~10.0", CBS_INSTALLED, 1_796_100_000),
            p("Package_for_DotNetRollup~31bf3856ad364e35~amd64~~10.0.4", CBS_INSTALLED, 1_796_100_000),
            p("Microsoft-Windows-Printing-Driver~31bf3856ad364e35", CBS_INSTALLED, 1_796_100_000),
        ];
        assert_eq!(latest_cumulative(&pkgs), Some(1_795_000_000));
        assert!(is_cumulative("package_for_rollupfix~x"));
        assert!(!is_cumulative("Package_for_Rollup"));
        assert_eq!(latest_cumulative(&[]), None);
        // kaputte Zeit → ignoriert
        assert_eq!(latest_cumulative(&[CbsPackage { name: "Package_for_RollupFix~a".into(), state: Some(CBS_INSTALLED), install_time: Some(5) }]), None);
    }

    #[test]
    fn update_alter_grenzen() {
        let now = 1_796_169_600;
        let at = |d: i64| eval_last_update(Some(now - d * 86_400), now).status;
        assert_eq!(at(44), Status::Good);
        assert_eq!(at(45), Status::Hint);
        assert_eq!(at(89), Status::Hint);
        assert_eq!(at(90), Status::Problem);
        assert_eq!(eval_last_update(None, now).status, Status::Unknown);
        assert!(eval_last_update(Some(now), now).explain.contains("Signaturen"));
    }

    #[test]
    fn neustart_laufzeit_aktivierung() {
        assert_eq!(eval_reboot(false, false).status, Status::Good);
        assert_eq!(eval_reboot(true, false).status, Status::Hint);
        assert_eq!(eval_reboot(false, true).status, Status::Hint);
        assert_eq!(eval_uptime(7 * 86_400 - 1, None).status, Status::Good);
        assert_eq!(eval_uptime(7 * 86_400, None).status, Status::Hint);
        assert!(eval_uptime(9 * 86_400, Some(true)).explain.contains("Herunterfahren"));
        assert!(!eval_uptime(9 * 86_400, Some(false)).explain.contains("Herunterfahren"));
        assert_eq!(eval_activation(&Val::ok("activated".into())).status, Status::Good);
        assert_eq!(eval_activation(&Val::ok("grace".into())).status, Status::Hint);
        assert_eq!(eval_activation(&Val::na("x")).status, Status::Unknown);
    }

    #[test]
    fn geraete_manager() {
        assert_eq!(eval_devices(&[]).status, Status::Good);
        let disabled = eval_devices(&[("WLAN".into(), 22)]);
        assert_eq!(disabled.status, Status::Good, "deaktiviert wird nur aufgelistet");
        assert_eq!(disabled.details.len(), 1);
        let f = eval_devices(&[("Kamera".into(), 28), ("WLAN".into(), 22)]);
        assert_eq!(f.status, Status::Hint);
        assert!(f.details[0].contains("Treiber nicht installiert"));
        assert_eq!(f.open.as_deref(), Some("devmgmt"));
        assert_eq!(problem_text(999), "Problemcode 999");
    }

    #[test]
    fn grafiktreiber() {
        assert_eq!(eval_gpu_driver(&[]).status, Status::Unknown);
        assert_eq!(eval_gpu_driver(&[("Intel UHD".into(), false)]).status, Status::Good);
        assert_eq!(eval_gpu_driver(&[("Microsoft Basic Display Adapter".into(), true)]).status, Status::Hint);
    }

    #[test]
    fn abstuerze_zusammenfassen() {
        let e = |t: i64, id: u32| CrashEvent { time: t, event_id: id };
        // ein Absturz mit drei Einträgen (41, 6008, 1001 kurz nacheinander)
        let one = [e(1000, 41), e(1030, 6008), e(1200, 1001)];
        assert_eq!(cluster_crashes(&one), vec![(1000, true)]);
        assert_eq!(eval_crashes(&one).status, Status::Hint);
        // zwei getrennte Abstürze
        let two = [e(1000, 41), e(1000 + CRASH_CLUSTER_SECS + 1, 41)];
        assert_eq!(cluster_crashes(&two).len(), 2);
        assert_eq!(eval_crashes(&two).status, Status::Hint);
        let three = [e(10, 41), e(100_000, 6008), e(200_000, 41), e(200_010, 6008)];
        assert_eq!(cluster_crashes(&three).len(), 3);
        assert_eq!(eval_crashes(&three).status, Status::Problem);
        assert_eq!(eval_crashes(&[]).status, Status::Good);
        // unsortiert
        assert_eq!(cluster_crashes(&[e(5000, 41), e(10, 41)]).len(), 2);
        assert!(eval_crashes(&one).explain.contains("hartes Ausschalten"));
    }
}
