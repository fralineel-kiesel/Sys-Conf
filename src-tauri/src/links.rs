//! Feste Liste von Webseiten und Store-Seiten, die Sys-Conf öffnen darf (Etappe 6, Regel 21).
//!
//! * Das Frontend schickt nur eine ID, die Adresse steht hier. Nie aus Presets oder Eingaben.
//! * Sys-Conf öffnet keinen Browser mit Adminrechten: Läuft Sys-Conf erhöht, bittet es den
//!   Explorer (der mit den normalen Rechten des Benutzers läuft), die Adresse zu öffnen –
//!   Weg nach Raymond Chen, „How can I launch an unelevated process from my elevated process and
//!   vice versa?“ (The Old New Thing, 18.11.2013): Desktop-Ansicht über `IShellWindows::FindWindowSW`
//!   → `IShellBrowser::QueryActiveShellView` → `IShellView::GetItemObject(SVGIO_BACKGROUND)` →
//!   `IShellFolderViewDual::Application` → `IShellDispatch2::ShellExecute`.
//!   Klappt das nicht (z. B. kein Explorer als Shell), wird NICHT erhöht geöffnet: Das Frontend
//!   zeigt dann die Adresse mit „Kopieren“.
//! * Sys-Conf lädt nichts herunter, speichert nichts und startet keinen Installer.

use serde::Serialize;

pub struct Link {
    pub id: &'static str,
    pub url: &'static str,
}

/// Die einzige Liste. Neue Einträge: Grund im PR, Quelle in docs/einrichten-quellen.md.
pub const LINKS: &[Link] = &[
    // Sophos Central (Login) – Installer dort im richtigen Konto herunterladen
    Link { id: "sophos-central", url: "https://central.sophos.com" },
    // STARFACE: Produktseite der Desktop- und Mobile-App und offizielle Download-Übersicht (alle Versionen)
    Link { id: "starface-app", url: "https://starface.com/produktwelt/desktop-mobile-app/" },
    Link { id: "starface-versions", url: "https://knowledge.starface.de/pages/viewpage.action?pageId=46564694" },
    // Microsoft PC Manager im Store – URI-Form laut Microsoft Learn „Using ms-windows-store URIs“ (ProductId)
    Link { id: "pcmanager-store", url: "ms-windows-store://pdp/?ProductId=9PM860492SZD" },
    // Etappe 7: Herstellerseiten der Browser (Ausweg, wenn winget scheitert). Am 16.12.2026 aufgerufen;
    // mozilla.org/de/firefox leitet auf www.firefox.com/de/ weiter – darum gleich das Ziel.
    Link { id: "vendor-chrome", url: "https://www.google.com/chrome/" },
    Link { id: "vendor-firefox", url: "https://www.firefox.com/de/" },
    Link { id: "vendor-mullvad", url: "https://mullvad.net/de/browser" },
    Link { id: "vendor-helium", url: "https://helium.computer/" },
    Link { id: "vendor-vivaldi", url: "https://vivaldi.com/de/" },
    Link { id: "vendor-brave", url: "https://brave.com/de/" },
    Link { id: "vendor-duckduckgo", url: "https://duckduckgo.com/windows" },
];

/// Adresse zu einer ID – unbekannte IDs werden abgewiesen.
pub fn url_for(id: &str) -> Result<&'static str, String> {
    LINKS.iter().find(|l| l.id == id).map(|l| l.url).ok_or_else(|| "Unbekanntes Ziel.".to_string())
}

/// Nur https und der Store – geprüft im Test und vor jedem Öffnen.
fn allowed_scheme(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("ms-windows-store://pdp/?ProductId=")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkInfo {
    pub id: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkOpened {
    /// true = geöffnet; false = nicht geöffnet (Adresse kopieren lassen)
    pub opened: bool,
    /// Sys-Conf läuft erhöht – geöffnet wurde über den Explorer (oder gar nicht)
    pub elevated: bool,
    pub url: String,
    pub message: String,
}

/// Liste für die Anzeige (Adresse zum Kopieren). Ändert nichts.
#[tauri::command]
pub fn links_list() -> Vec<LinkInfo> {
    LINKS.iter().map(|l| LinkInfo { id: l.id.into(), url: l.url.into() }).collect()
}

/// Ziel aus der festen Liste öffnen – nie mit Adminrechten.
#[tauri::command]
pub async fn link_open(id: String) -> Result<LinkOpened, String> {
    let url = url_for(&id)?;
    if !allowed_scheme(url) {
        return Err("Unbekanntes Ziel.".into());
    }
    crate::blocking(move || Ok(open(url))).await
}

/// Webseite öffnen – nie mit Adminrechten (Regel 21). Erhöht: über den Explorer, sonst ShellExecuteW.
/// Auch für die übrigen Browser-Ziele (Release-Seite, PawnIO-Info, App Installer im Store).
pub fn open_web(url: &str) -> Result<(), String> {
    if crate::system::is_admin() {
        imp::open_via_explorer(url)
    } else {
        crate::desktop::shell_open(url).map_err(|_| "Windows konnte die Adresse nicht öffnen.".to_string())
    }
}

fn open(url: &'static str) -> LinkOpened {
    let elevated = crate::system::is_admin();
    let result = open_web(url);
    match result {
        Ok(()) => LinkOpened { opened: true, elevated, url: url.into(), message: String::new() },
        Err(e) => LinkOpened {
            opened: false,
            elevated,
            url: url.into(),
            message: if elevated {
                format!("Nicht geöffnet – Sys-Conf öffnet keinen Browser mit Adminrechten ({e}). Adresse kopieren und selbst öffnen.")
            } else {
                format!("{e} Adresse kopieren und selbst öffnen.")
            },
        },
    }
}

#[cfg(windows)]
mod imp {
    use windows::core::{Interface, BSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch, IServiceProvider, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellView, IShellWindows, ShellWindows, CSIDL_DESKTOP, SID_STopLevelBrowser, SVGIO_BACKGROUND, SWC_DESKTOP,
        SWFO_NEEDDISPATCH,
    };

    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            // SAFETY: gehört zum erfolgreichen CoInitializeEx in diesem Thread.
            unsafe { CoUninitialize() };
        }
    }

    /// Den Explorer (Desktop) bitten, `url` zu öffnen – so läuft der Browser mit den normalen
    /// Rechten des Benutzers, nicht mit unseren Adminrechten.
    pub fn open_via_explorer(url: &str) -> Result<(), String> {
        let url = url.to_string();
        // Eigener Thread mit eigener COM-Wohnung (STA, wie es die Shell-Objekte erwarten)
        std::thread::spawn(move || run(&url)).join().map_err(|_| "unerwarteter Fehler".to_string())?
    }

    fn run(url: &str) -> Result<(), String> {
        // SAFETY: Standard-Initialisierung; mit Guard wieder abgemeldet.
        let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if init.is_err() {
            return Err(format!("COM nicht verfügbar, 0x{:08X}", init.0 as u32));
        }
        let _com = ComGuard;
        let fail = |what: &str, e: windows::core::Error| format!("{what}: 0x{:08X}", e.code().0 as u32);
        // SAFETY: COM ist initialisiert; jeder Rückgabewert wird geprüft, Zeiger leben bis zum Ende.
        unsafe {
            let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).map_err(|e| fail("Explorer nicht erreichbar", e))?;
            let loc = VARIANT::from(CSIDL_DESKTOP as i32);
            let root = VARIANT::default();
            let mut hwnd = 0i32;
            let disp: IDispatch = windows.FindWindowSW(&loc, &root, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH).map_err(|e| fail("Desktop nicht gefunden", e))?;
            let sp: IServiceProvider = disp.cast().map_err(|e| fail("Desktop", e))?;
            let browser: IShellBrowser = sp.QueryService(&SID_STopLevelBrowser).map_err(|e| fail("Desktop", e))?;
            let view: IShellView = browser.QueryActiveShellView().map_err(|e| fail("Desktop-Ansicht", e))?;
            let bg: IDispatch = view.GetItemObject(SVGIO_BACKGROUND).map_err(|e| fail("Desktop-Ansicht", e))?;
            let folder: IShellFolderViewDual = bg.cast().map_err(|e| fail("Desktop-Ansicht", e))?;
            let app: IShellDispatch2 = folder.Application().map_err(|e| fail("Shell", e))?.cast().map_err(|e| fail("Shell", e))?;
            // Achtung: andere Reihenfolge als ShellExecuteW (Datei, Argumente, Ordner, Verb, Anzeige)
            app.ShellExecute(&BSTR::from(url), &VARIANT::from(""), &VARIANT::from(""), &VARIANT::from("open"), &VARIANT::from(1i32 /* SW_SHOWNORMAL */))
                .map_err(|e| fail("Öffnen", e))?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn open_via_explorer(_url: &str) -> Result<(), String> {
        Err("nur unter Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbekannte_id_wird_abgewiesen() {
        assert!(url_for("sophos-central").is_ok());
        for bad in ["", "https://central.sophos.com", "../sophos-central", "SOPHOS-CENTRAL", "sophos-central ", "file:///C:/Windows"] {
            assert!(url_for(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn nur_https_und_store() {
        for l in LINKS {
            assert!(allowed_scheme(l.url), "{}", l.url);
            assert!(!l.url.contains(char::is_whitespace), "{}", l.url);
            assert!(!LINKS.iter().any(|x| x.id == l.id && !std::ptr::eq(x, l)), "doppelt: {}", l.id);
        }
        assert!(!allowed_scheme("http://example.com"));
        assert!(!allowed_scheme("file:///C:/x"));
        assert!(!allowed_scheme("ms-settings:privacy"));
    }

    #[test]
    fn herstellerseiten_der_browser() {
        for id in ["vendor-chrome", "vendor-firefox", "vendor-mullvad", "vendor-helium", "vendor-vivaldi", "vendor-brave", "vendor-duckduckgo"] {
            let url = url_for(id).unwrap();
            assert!(url.starts_with("https://"), "{id}");
        }
        assert_eq!(url_for("vendor-firefox").unwrap(), "https://www.firefox.com/de/");
    }

    #[test]
    fn store_link_laut_learn() {
        assert_eq!(url_for("pcmanager-store").unwrap(), "ms-windows-store://pdp/?ProductId=9PM860492SZD");
    }
}
