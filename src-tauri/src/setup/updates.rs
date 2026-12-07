//! Bereich „Updates“ – **nur suchen und anzeigen**, nie herunterladen oder installieren.
//!
//! Windows Update Agent API (COM): `UpdateSession` → `CreateUpdateSearcher` →
//! `BeginSearch("IsInstalled=0 and IsHidden=0")` (Kriterium wörtlich aus dem Beispiel der
//! Learn-Seite `IUpdateSearcher::Search`) → `EndSearch`. Abbrechen über `ISearchJob::RequestAbort`.
//! Sys-Conf ruft Download/Installation nie auf. Installieren übernimmt Windows Update
//! (`ms-settings:windowsupdate`). Nur auf Klick, ein Lauf gleichzeitig, eigener Thread.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const CRITERIA: &str = "IsInstalled=0 and IsHidden=0";
/// Spätestens dann gibt Sys-Conf auf (die Suche kann auf langsamen PCs Minuten dauern).
pub const SEARCH_TIMEOUT_SECS: u64 = 15 * 60;
const MAX_UPDATES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateCategory {
    Security,
    Driver,
    Quality,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateItem {
    pub title: String,
    /// „KB5031234“ (falls vorhanden)
    pub kb: Option<String>,
    pub category: UpdateCategory,
    /// ungefähre Grösse in Bytes (höchste Downloadgrösse laut Windows), None = unbekannt
    pub size: Option<u64>,
    pub reboot: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResult {
    pub updates: Vec<UpdateItem>,
    pub cancelled: bool,
    /// Ausstehender Neustart (dieselbe Erkennung wie die Checks)
    pub reboot_pending: bool,
}

/// Rohdaten eines Updates (aus COM gelesen) – Einordnung ist rein und getestet.
#[derive(Debug, Clone, Default)]
pub struct RawUpdate {
    pub title: String,
    pub kbs: Vec<String>,
    /// IUpdate::Type: 1 = Software, 2 = Treiber
    pub update_type: i32,
    /// MsrcSeverity (Sicherheitsbewertung, leer = keine)
    pub msrc_severity: String,
    /// Namen der Kategorien (je nach Sprache von Windows Update)
    pub categories: Vec<String>,
    pub max_size: Option<f64>,
    /// RebootBehavior ≠ NeverReboots
    pub may_reboot: bool,
}

/// Einordnung: Treiber (Typ 2) → Sicherheit (MSRC-Bewertung oder Kategorie) → Qualität → Sonstige.
pub fn categorize(r: &RawUpdate) -> UpdateCategory {
    let cats: Vec<String> = r.categories.iter().map(|c| c.to_lowercase()).collect();
    let has = |words: &[&str]| cats.iter().any(|c| words.iter().any(|w| c.contains(w)));
    if r.update_type == 2 || has(&["driver", "treiber"]) {
        UpdateCategory::Driver
    } else if !r.msrc_severity.trim().is_empty() || has(&["security", "sicherheit"]) {
        UpdateCategory::Security
    } else if has(&["critical", "kritisch", "update rollup", "updaterollup", "updates", "update"]) && !has(&["definition", "upgrade", "feature pack"]) {
        UpdateCategory::Quality
    } else {
        UpdateCategory::Other
    }
}

/// KB-Nummer: nur Ziffern (Windows liefert „5031234“).
pub fn kb_of(kbs: &[String]) -> Option<String> {
    kbs.iter().map(|k| k.trim().trim_start_matches("KB").trim_start_matches("kb")).find(|k| !k.is_empty() && k.len() <= 10 && k.bytes().all(|b| b.is_ascii_digit())).map(|k| format!("KB{k}"))
}

fn clean_title(t: &str) -> String {
    let s: String = t.chars().filter(|c| !c.is_control()).take(300).collect();
    if s.trim().is_empty() {
        "(ohne Titel)".into()
    } else {
        s.trim().to_string()
    }
}

pub fn to_item(r: &RawUpdate) -> UpdateItem {
    UpdateItem {
        title: clean_title(&r.title),
        kb: kb_of(&r.kbs),
        category: categorize(r),
        size: r.max_size.filter(|s| s.is_finite() && *s > 0.0 && *s < 1e15).map(|s| s as u64),
        reboot: r.may_reboot,
    }
}

/// DECIMAL (96-Bit-Ganzzahl, Skala, Vorzeichen) → f64. Rein, getestet.
pub fn decimal_to_f64(hi32: u32, lo64: u64, scale: u8, negative: bool) -> Option<f64> {
    if scale > 28 {
        return None;
    }
    let v = (hi32 as f64) * 18_446_744_073_709_551_616.0 + lo64 as f64;
    let v = v / 10f64.powi(scale as i32);
    Some(if negative { -v } else { v })
}

/// Fehler der Suche → verständlicher Satz.
pub fn search_error(hresult: u32) -> String {
    match hresult {
        0x8007_0005 => "Zugriff verweigert – Windows erlaubt diesem Konto die Suche nicht.".into(),
        0x8024_402C | 0x8024_401B | 0x8024_402F | 0x8024_4022 => format!("Keine Verbindung zum Update-Server (0x{hresult:08X}). Internet prüfen."),
        0x8024_0024 => "Windows meldet: keine Updates (0x80240024).".into(),
        0x8024_A000 => "Windows Update ist gerade beschäftigt oder deaktiviert (0x8024A000).".into(),
        0x8024_0438 | 0x8024_0437 => format!("Windows Update ist durch eine Einstellung oder Richtlinie eingeschränkt (0x{hresult:08X})."),
        c => format!("Die Suche ist fehlgeschlagen (Fehler 0x{c:08X})."),
    }
}

static RUNNING: Mutex<()> = Mutex::new(());
static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Suche (blockiert bis fertig, abgebrochen oder Zeitlimit). Nur auf Klick.
pub fn search() -> Result<UpdateResult, String> {
    let _g = RUNNING.try_lock().map_err(|_| "Es läuft schon eine Suche.")?;
    CANCEL.store(false, Ordering::SeqCst);
    let (raw, cancelled) = imp::search(&CANCEL)?;
    let (cbs, wu) = crate::checks::windows::reboot_flags();
    Ok(UpdateResult { updates: raw.iter().take(MAX_UPDATES).map(to_item).collect(), cancelled, reboot_pending: cbs || wu })
}

#[cfg(windows)]
mod imp {
    use super::{decimal_to_f64, search_error, RawUpdate, CRITERIA, SEARCH_TIMEOUT_SECS};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, BSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::System::UpdateAgent::{
        ISearchCompletedCallback, ISearchCompletedCallbackArgs, ISearchCompletedCallback_Impl, ISearchJob, IUpdateSession, UpdateSession, irbNeverReboots, utDriver,
    };
    use windows::Win32::System::Variant::VARIANT;

    /// Leerer Rückruf: Wir fragen `IsCompleted` selbst ab (so lässt sich zwischendurch abbrechen).
    #[implement(ISearchCompletedCallback)]
    struct Done;

    impl ISearchCompletedCallback_Impl for Done_Impl {
        fn Invoke(&self, _job: windows::core::Ref<'_, ISearchJob>, _args: windows::core::Ref<'_, ISearchCompletedCallbackArgs>) -> windows::core::Result<()> {
            Ok(())
        }
    }

    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            // SAFETY: gehört zum erfolgreichen CoInitializeEx in diesem Thread.
            unsafe { CoUninitialize() };
        }
    }

    fn hr(e: &windows::core::Error) -> u32 {
        e.code().0 as u32
    }

    pub fn search(cancel: &'static AtomicBool) -> Result<(Vec<RawUpdate>, bool), String> {
        // Eigener Thread mit eigener COM-Wohnung (MTA) – blockiert die Oberfläche nicht.
        std::thread::spawn(move || run(cancel)).join().map_err(|_| "Die Suche ist unerwartet abgebrochen.".to_string())?
    }

    fn run(cancel: &AtomicBool) -> Result<(Vec<RawUpdate>, bool), String> {
        // SAFETY: Standard-Initialisierung; mit Guard wieder abgemeldet.
        let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if init.is_err() {
            return Err(format!("COM nicht verfügbar (0x{:08X}).", init.0 as u32));
        }
        let _com = ComGuard;
        // SAFETY: COM ist initialisiert; Rückgabewerte werden geprüft.
        unsafe {
            let session: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER).map_err(|e| search_error(hr(&e)))?;
            session.SetClientApplicationID(&BSTR::from("Sys-Conf")).ok();
            let searcher = session.CreateUpdateSearcher().map_err(|e| search_error(hr(&e)))?;
            let cb: ISearchCompletedCallback = Done.into();
            let job = searcher.BeginSearch(&BSTR::from(CRITERIA), &cb, &VARIANT::default()).map_err(|e| search_error(hr(&e)))?;
            let start = Instant::now();
            let mut cancelled = false;
            loop {
                if job.IsCompleted().map(|b| b.as_bool()).unwrap_or(true) {
                    break;
                }
                if cancel.load(Ordering::SeqCst) || start.elapsed() > Duration::from_secs(SEARCH_TIMEOUT_SECS) {
                    let _ = job.RequestAbort();
                    cancelled = true;
                    // kurz warten, bis Windows den Abbruch bestätigt
                    let wait = Instant::now();
                    while !job.IsCompleted().map(|b| b.as_bool()).unwrap_or(true) && wait.elapsed() < Duration::from_secs(10) {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            let result = searcher.EndSearch(&job);
            let _ = job.CleanUp();
            if cancelled {
                return Ok((Vec::new(), true));
            }
            let result = result.map_err(|e| search_error(hr(&e)))?;
            let list = result.Updates().map_err(|e| search_error(hr(&e)))?;
            let n = list.Count().unwrap_or(0).clamp(0, 2000);
            let mut out = Vec::new();
            for i in 0..n {
                let Ok(u) = list.get_Item(i) else { continue };
                let mut r = RawUpdate { title: u.Title().map(|b| b.to_string()).unwrap_or_default(), ..Default::default() };
                if let Ok(kbs) = u.KBArticleIDs() {
                    for k in 0..kbs.Count().unwrap_or(0).clamp(0, 20) {
                        if let Ok(s) = kbs.get_Item(k) {
                            r.kbs.push(s.to_string());
                        }
                    }
                }
                r.update_type = u.Type().map(|t| t.0).unwrap_or(1);
                if r.update_type == utDriver.0 {
                    r.update_type = 2;
                }
                r.msrc_severity = u.MsrcSeverity().map(|b| b.to_string()).unwrap_or_default();
                if let Ok(cats) = u.Categories() {
                    for c in 0..cats.Count().unwrap_or(0).clamp(0, 20) {
                        if let Ok(cat) = cats.get_Item(c) {
                            if let Ok(name) = cat.Name() {
                                r.categories.push(name.to_string());
                            }
                        }
                    }
                }
                if let Ok(d) = u.MaxDownloadSize() {
                    // DECIMAL: Unions, beide Lesarten sind gültige Ganzzahlen (Doku: wtypes.h)
                    let lo = d.Anonymous2.Lo64;
                    let sign = d.Anonymous1.Anonymous.sign;
                    let scale = d.Anonymous1.Anonymous.scale;
                    r.max_size = decimal_to_f64(d.Hi32, lo, scale, sign != 0);
                }
                r.may_reboot = u.InstallationBehavior().and_then(|b| b.RebootBehavior()).map(|rb| rb != irbNeverReboots).unwrap_or(false);
                out.push(r);
            }
            let _ = cb.as_raw();
            Ok((out, false))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::RawUpdate;
    use std::sync::atomic::AtomicBool;
    pub fn search(_cancel: &'static AtomicBool) -> Result<(Vec<RawUpdate>, bool), String> {
        Err("Nur unter Windows verfügbar.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(t: i32, msrc: &str, cats: &[&str]) -> RawUpdate {
        RawUpdate { title: "x".into(), update_type: t, msrc_severity: msrc.into(), categories: cats.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn kategorien() {
        assert_eq!(categorize(&raw(2, "", &["Drivers"])), UpdateCategory::Driver);
        assert_eq!(categorize(&raw(1, "", &["Treiber"])), UpdateCategory::Driver);
        assert_eq!(categorize(&raw(1, "Critical", &["Windows 11"])), UpdateCategory::Security);
        assert_eq!(categorize(&raw(1, "", &["Security Updates", "Windows 11"])), UpdateCategory::Security);
        assert_eq!(categorize(&raw(1, "", &["Sicherheitsupdates"])), UpdateCategory::Security);
        assert_eq!(categorize(&raw(1, "", &["Updates", "Windows 11"])), UpdateCategory::Quality);
        assert_eq!(categorize(&raw(1, "", &["Critical Updates"])), UpdateCategory::Quality);
        assert_eq!(categorize(&raw(1, "", &["Definition Updates", "Microsoft Defender Antivirus"])), UpdateCategory::Other);
        assert_eq!(categorize(&raw(1, "", &["Upgrades"])), UpdateCategory::Other);
        assert_eq!(categorize(&raw(1, "", &[])), UpdateCategory::Other);
    }

    #[test]
    fn kb_nummer() {
        assert_eq!(kb_of(&["5031234".into()]).as_deref(), Some("KB5031234"));
        assert_eq!(kb_of(&["KB5031234".into()]).as_deref(), Some("KB5031234"));
        assert_eq!(kb_of(&["".into(), "abc".into()]), None);
        assert_eq!(kb_of(&[]), None);
    }

    #[test]
    fn dezimal_groesse() {
        assert_eq!(decimal_to_f64(0, 123_456_789, 0, false), Some(123_456_789.0));
        assert_eq!(decimal_to_f64(0, 15, 1, false), Some(1.5));
        assert_eq!(decimal_to_f64(1, 0, 0, false), Some(18_446_744_073_709_551_616.0));
        assert_eq!(decimal_to_f64(0, 1, 29, false), None);
        let it = to_item(&RawUpdate { max_size: Some(-5.0), title: "\u{7}Titel".into(), ..Default::default() });
        assert_eq!(it.size, None, "negativ = unbekannt");
        assert_eq!(it.title, "Titel");
        assert_eq!(to_item(&RawUpdate::default()).title, "(ohne Titel)");
    }

    #[test]
    fn fehlertexte() {
        assert!(search_error(0x8007_0005).contains("Zugriff verweigert"));
        assert!(search_error(0x8024_402C).contains("Internet"));
        assert!(search_error(0x1234_5678).contains("0x12345678"));
        assert_eq!(CRITERIA, "IsInstalled=0 and IsHidden=0");
    }
}
