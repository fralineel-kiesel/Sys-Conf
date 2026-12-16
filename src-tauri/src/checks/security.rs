//! Gruppe „Sicherheit“: Virenschutz, Firewall, Verschlüsselung, Secure Boot, TPM.
//!
//! Datenquellen:
//! * Virenschutz/Firewall: Windows-Sicherheitscenter – `WscGetSecurityProviderHealth` (wscapi)
//!   für den Zustand, Produktnamen über die COM-Schnittstelle `IWSCProductList` (auch
//!   Drittanbieter). Klappt die Namensabfrage nicht, bleibt die Bewertung trotzdem gültig.
//! * Verschlüsselung: Shell-Eigenschaft `System.Volume.BitLockerProtection` (ohne Adminrechte,
//!   dieselbe Quelle wie das Schloss-Symbol im Explorer). Fehlt sie und läuft Sys-Conf als
//!   Admin: festes PowerShell-Skript mit `Win32_EncryptableVolume` (nur Status-Zahlen).
//!   **Wiederherstellungsschlüssel werden nie gelesen oder angezeigt.**
//! * Secure Boot / TPM: wie Infos (`sysinfo.rs`: GetFirmwareType, Registry, TBS).

use super::{Finding, Status, IT_HINT};
use crate::sysinfo::Tpm;
use crate::val::Val;

const G: &str = "security";

// ---------------------------------------------------------------------------
// Virenschutz / Firewall
// ---------------------------------------------------------------------------

/// Zustand laut Sicherheitscenter (WSC_SECURITY_PROVIDER_HEALTH).
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Good,
    NotMonitored,
    Poor,
    Snooze,
}

impl Health {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn from_raw(v: i32) -> Option<Health> {
        match v {
            0 => Some(Health::Good),
            1 => Some(Health::NotMonitored),
            2 => Some(Health::Poor),
            3 => Some(Health::Snooze),
            _ => None,
        }
    }
}

/// Ein Sicherheitsprodukt laut Sicherheitscenter.
#[derive(Debug, Clone, PartialEq)]
pub struct Product {
    pub name: String,
    /// WSC_SECURITY_PRODUCT_STATE: 0 an, 1 aus, 2 pausiert, 3 abgelaufen
    pub state: i32,
    /// Signaturen aktuell (nur Virenschutz sinnvoll)
    pub up_to_date: Option<bool>,
}

fn names_on(products: &[Product]) -> Vec<&str> {
    products.iter().filter(|p| p.state == 0).map(|p| p.name.as_str()).collect()
}

pub fn eval_antivirus(health: Option<Health>, products: &[Product]) -> Finding {
    let id = "antivirus";
    let title = "Virenschutz";
    let on = names_on(products);
    let names = if on.is_empty() { String::new() } else { on.join(", ") };
    let steps: &[&str] = &[
        "Windows-Sicherheit öffnen → Viren- & Bedrohungsschutz: Zustand und Hinweise lesen.",
        "Ist ein fremdes Virenschutz-Programm abgelaufen: verlängern oder deinstallieren (dann übernimmt Microsoft Defender).",
        IT_HINT,
    ];
    match health {
        Some(Health::Good) => Finding::new(
            id,
            G,
            title,
            Status::Good,
            if names.is_empty() { "aktiv".to_string() } else { names },
            "Laut Windows-Sicherheitscenter ist ein Virenschutz aktiv und aktuell.",
        ),
        Some(Health::Snooze) => Finding::new(id, G, title, Status::Hint, if names.is_empty() { "eingeschränkt".to_string() } else { format!("{names} – eingeschränkt") }, "Der Virenschutz ist pausiert oder nur eingeschränkt aktiv.")
            .steps(steps)
            .open("virus"),
        Some(Health::Poor) => {
            let outdated = products.iter().any(|p| p.state == 0 && p.up_to_date == Some(false));
            let (value, explain) = if on.is_empty() {
                ("kein aktiver Virenschutz".to_string(), "Laut Windows-Sicherheitscenter schützt gerade kein Virenschutz das Gerät.")
            } else if outdated {
                (format!("{names} – veraltet"), "Der Virenschutz läuft, aber seine Signaturen sind veraltet – neue Schädlinge erkennt er nicht.")
            } else {
                (format!("{names} – Problem"), "Laut Windows-Sicherheitscenter ist der Virenschutz nicht in Ordnung.")
            };
            Finding::new(id, G, title, Status::Problem, value, explain).steps(steps).open("virus")
        }
        Some(Health::NotMonitored) | None => {
            Finding::unknown(id, G, title, "Das Windows-Sicherheitscenter überwacht den Virenschutz nicht (Dienst aus oder nicht vorhanden).").open("security")
        }
    }
}

pub fn eval_firewall(health: Option<Health>, products: &[Product]) -> Finding {
    let id = "firewall";
    let title = "Firewall";
    let on = names_on(products);
    let names = if on.is_empty() { "Windows-Firewall".to_string() } else { on.join(", ") };
    let steps: &[&str] = &["Windows-Sicherheit → Firewall & Netzwerkschutz öffnen und die Firewall für alle Netzwerke einschalten.", IT_HINT];
    match health {
        Some(Health::Good) => Finding::new(id, G, title, Status::Good, format!("{names} – an"), "Die Firewall ist eingeschaltet."),
        Some(Health::Snooze) => Finding::new(id, G, title, Status::Hint, "eingeschränkt", "Die Firewall ist nicht für alle Netzwerke aktiv.").steps(steps).open("firewall"),
        Some(Health::Poor) => Finding::new(id, G, title, Status::Problem, "aus", "Die Firewall ist ausgeschaltet – das Gerät ist im Netzwerk ungeschützt.").steps(steps).open("firewall"),
        Some(Health::NotMonitored) | None => Finding::unknown(id, G, title, "Das Windows-Sicherheitscenter überwacht die Firewall nicht (Dienst aus oder nicht vorhanden).").open("firewall"),
    }
}

// ---------------------------------------------------------------------------
// BitLocker / Geräteverschlüsselung
// ---------------------------------------------------------------------------

/// Werte von `System.Volume.BitLockerProtection` (wie der Explorer sie nutzt; nicht offiziell
/// dokumentiert – siehe „ungeprüft“ im PR).
pub mod bl {
    pub const ON: i32 = 1;
    pub const OFF: i32 = 2;
    pub const ENCRYPTING: i32 = 3;
    pub const DECRYPTING: i32 = 4;
    pub const SUSPENDED: i32 = 5;
    pub const LOCKED: i32 = 6;
    pub const WAITING: i32 = 8;
}

/// Win32_EncryptableVolume (ProtectionStatus 0 aus/1 an/2 unbekannt, ConversionStatus
/// 0 entschlüsselt, 1 verschlüsselt, 2 wird verschlüsselt, 3 wird entschlüsselt, 4/5 angehalten)
/// → dieselben Codes wie die Shell-Eigenschaft.
pub fn cim_to_code(protection: u32, conversion: u32) -> Option<i32> {
    Some(match (protection, conversion) {
        (_, 0) => bl::OFF,
        (1, 1) => bl::ON,
        (0, 1) => bl::SUSPENDED,
        (_, 2) | (_, 4) => bl::ENCRYPTING,
        (_, 3) | (_, 5) => bl::DECRYPTING,
        _ => return None,
    })
}

/// Antwort des festen PowerShell-Skripts: "ProtectionStatus|ConversionStatus" oder "none".
pub fn parse_cim(text: &str) -> Option<i32> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let (p, c) = line.split_once('|')?;
    cim_to_code(p.trim().parse().ok()?, c.trim().parse().ok()?)
}

pub fn eval_bitlocker(letter: &str, code: Option<i32>) -> Finding {
    let id = "bitlocker";
    let title = format!("Verschlüsselung {letter}");
    let hint_steps: &[&str] = &[
        "BitLocker-Verwaltung öffnen (Windows Pro/Enterprise) bzw. Einstellungen → Datenschutz und Sicherheit → Geräteverschlüsselung (Windows Home).",
        "Vor dem Einschalten: Wiederherstellungsschlüssel sicher aufbewahren (Microsoft-Konto, Firmen-Verzeichnis oder Ausdruck).",
        IT_HINT,
    ];
    let hint = |value: &str, explain: &str| Finding::new(id, G, title.clone(), Status::Hint, value, explain).steps(hint_steps).open("bitlocker");
    match code {
        Some(bl::ON) => Finding::new(id, G, title.clone(), Status::Good, "verschlüsselt, Schutz an", "Das Systemlaufwerk ist verschlüsselt – bei Verlust oder Diebstahl sind die Daten geschützt."),
        Some(bl::ENCRYPTING) => Finding::new(id, G, title.clone(), Status::Good, "wird gerade verschlüsselt", "Die Verschlüsselung läuft; das Gerät kann normal benutzt werden."),
        Some(bl::OFF) => hint("nicht verschlüsselt", "Bei Verlust oder Diebstahl kann jeder die Daten auf dem Laufwerk lesen."),
        Some(bl::DECRYPTING) => hint("wird gerade entschlüsselt", "Die Verschlüsselung wird gerade entfernt – danach sind die Daten ungeschützt."),
        Some(bl::SUSPENDED) => hint(
            "verschlüsselt, Schutz angehalten",
            "Der Schutz ist angehalten (z. B. für ein BIOS-Update) – der Schlüssel liegt offen auf dem Laufwerk. Nach einem Neustart geht er meist wieder an.",
        ),
        Some(bl::WAITING) => hint(
            "wartet auf Aktivierung",
            "Die Geräteverschlüsselung ist vorbereitet, aber noch nicht aktiv – meist fehlt die Anmeldung mit einem Microsoft- oder Firmenkonto.",
        ),
        Some(bl::LOCKED) => Finding::unknown(id, G, title.clone(), "Das Laufwerk meldet sich als gesperrt."),
        Some(other) => Finding::unknown(id, G, title.clone(), format!("Unbekannter Verschlüsselungsstatus ({other}).")),
        None => Finding::unknown(id, G, title.clone(), "Windows meldet für das Systemlaufwerk keinen Verschlüsselungsstatus."),
    }
}

// ---------------------------------------------------------------------------
// Secure Boot / TPM
// ---------------------------------------------------------------------------

/// `secure_boot` aus sysinfo: "on" | "off" | "unsupported".
pub fn eval_secure_boot(legacy: bool, secure_boot: &Val<String>) -> Finding {
    let id = "secure-boot";
    let title = "Secure Boot";
    let steps: &[&str] = &[
        "Im UEFI/BIOS-Setup Secure Boot einschalten (Taste beim Start je nach Hersteller F2, F10, F12 oder Entf).",
        "Bei „Legacy/CSM“: Umstellung auf UEFI ist nötig – das Systemlaufwerk muss dafür GPT sein (vorher sichern!).",
        IT_HINT,
    ];
    match secure_boot {
        Val::Ok { v } if v == "on" => Finding::new(id, G, title, Status::Good, "an", "Secure Boot verhindert, dass beim Start manipulierte Software geladen wird."),
        Val::Ok { v } if v == "off" => Finding::new(id, G, title, Status::Hint, "aus", "Secure Boot ist ausgeschaltet – Schadsoftware könnte sich vor Windows einnisten.").steps(steps).open("msinfo"),
        Val::Ok { .. } => Finding::new(
            id,
            G,
            title,
            Status::Hint,
            if legacy { "nicht verfügbar (Legacy-BIOS)" } else { "nicht verfügbar" },
            "Das Gerät startet ohne Secure Boot – Schadsoftware könnte sich vor Windows einnisten.",
        )
        .steps(steps)
        .open("msinfo"),
        Val::Na { why } => Finding::unknown(id, G, title, why.clone()),
        _ => Finding::unknown(id, G, title, "Der Startmodus ist nicht lesbar."),
    }
}

pub fn eval_tpm(tpm: &Val<Tpm>) -> Finding {
    let id = "tpm";
    let title = "TPM";
    let t = match tpm {
        Val::Ok { v } => v,
        Val::Na { why } => return Finding::unknown(id, G, title, why.clone()),
        _ => return Finding::unknown(id, G, title, "Das TPM ist nicht abfragbar."),
    };
    let steps: &[&str] = &[
        "Im UEFI/BIOS-Setup das TPM einschalten – oft heisst es „Intel PTT“ (Intel) oder „fTPM“ (AMD).",
        "Danach in der TPM-Verwaltung prüfen, ob es „bereit“ ist.",
        IT_HINT,
    ];
    if !t.present {
        return Finding::new(id, G, title, Status::Hint, "nicht gefunden", "Windows findet kein TPM – oft ist es nur im UEFI ausgeschaltet. Ohne TPM 2.0 gibt es kein Windows 11 und keine sichere Verschlüsselung.")
            .steps(steps)
            .open("tpm");
    }
    match t.version.as_str() {
        "2.0" => Finding::new(id, G, title, Status::Good, if t.ready { "2.0, bereit" } else { "2.0" }, "Das Gerät hat ein TPM 2.0 (Sicherheitschip für Schlüssel, BitLocker und Windows Hello)."),
        "1.2" => Finding::new(id, G, title, Status::Hint, "1.2", "TPM 1.2 ist veraltet – Windows 11 verlangt TPM 2.0.")
            .steps(&["Prüfen, ob es für das Gerät ein Firmware-Update auf TPM 2.0 gibt (Hersteller-Support).", IT_HINT])
            .open("tpm"),
        _ => Finding::unknown(id, G, title, "Das TPM meldet keine Version."),
    }
}

// ---------------------------------------------------------------------------
// Jobs
// ---------------------------------------------------------------------------

pub fn antivirus() -> Vec<Finding> {
    let (health, products) = sys::provider(sys::ANTIVIRUS);
    vec![eval_antivirus(health, &products)]
}

/// Firewall-Produkte laut Sicherheitscenter (für die Reparatur „Firewall ein“: Fremd-Firewall erkennen).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn firewall_products() -> Vec<Product> {
    sys::provider(sys::FIREWALL).1
}

pub fn firewall() -> Vec<Finding> {
    let (health, products) = sys::provider(sys::FIREWALL);
    vec![eval_firewall(health, &products)]
}

/// Festes Skript (keine Eingaben): nur die beiden Status-Zahlen des Systemlaufwerks.
const BITLOCKER_SCRIPT: &str = "$d=$env:SystemDrive; \
    $v=Get-CimInstance -Namespace root/cimv2/Security/MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -ErrorAction Stop | \
    Where-Object { $_.DriveLetter -eq $d } | Select-Object -First 1; \
    if ($v) { '{0}|{1}' -f $v.ProtectionStatus, $v.ConversionStatus } else { 'none' }";

pub fn bitlocker() -> Vec<Finding> {
    let letter = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
    if let Some(code) = sys::bitlocker_shell(&letter) {
        return vec![eval_bitlocker(&letter, Some(code))];
    }
    if !crate::system::is_admin() {
        return vec![Finding::needs_admin("bitlocker", G, format!("Verschlüsselung {letter}"), "Windows meldet den Status ohne Adminrechte nicht.")];
    }
    match crate::ps::run_fixed(BITLOCKER_SCRIPT, std::time::Duration::from_secs(15)) {
        Ok(text) if text.trim() == "none" => vec![Finding::unknown(
            "bitlocker",
            G,
            format!("Verschlüsselung {letter}"),
            "BitLocker ist auf diesem Gerät nicht verfügbar (z. B. Windows Home ohne Geräteverschlüsselung).",
        )],
        Ok(text) => vec![eval_bitlocker(&letter, parse_cim(&text))],
        Err(e) => vec![Finding::unknown("bitlocker", G, format!("Verschlüsselung {letter}"), e)],
    }
}

pub fn secure_boot() -> Vec<Finding> {
    let (mode, legacy) = crate::sysinfo::imp::boot_mode();
    if let Val::Na { why } = &mode {
        return vec![Finding::unknown("secure-boot", G, "Secure Boot", why.clone())];
    }
    vec![eval_secure_boot(legacy, &crate::sysinfo::imp::secure_boot(legacy))]
}

pub fn tpm() -> Vec<Finding> {
    vec![eval_tpm(&crate::sysinfo::imp::tpm())]
}

// ---------------------------------------------------------------------------
// Windows: Sicherheitscenter (COM) und Shell-Eigenschaft
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod sys {
    use super::{Health, Product};
    use crate::winutil::wide;
    use std::ffi::c_void;
    use windows_sys::core::{GUID, HRESULT};

    pub const ANTIVIRUS: i32 = windows_sys::Win32::System::SecurityCenter::WSC_SECURITY_PROVIDER_ANTIVIRUS;
    pub const FIREWALL: i32 = windows_sys::Win32::System::SecurityCenter::WSC_SECURITY_PROVIDER_FIREWALL;

    /// COM für diesen Thread (Worker-Thread der Prüfung) – wird beim Verlassen wieder abgemeldet.
    struct Com(bool);
    impl Com {
        fn init() -> Com {
            use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
            // SAFETY: einfacher Aufruf; S_OK/S_FALSE verlangen ein CoUninitialize.
            let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) };
            Com(hr >= 0)
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: passend zu CoInitializeEx.
                unsafe { windows_sys::Win32::System::Com::CoUninitialize() };
            }
        }
    }

    /// Ein COM-Zeiger, der sich selbst freigibt (Release = 3. Eintrag der vtable).
    struct ComPtr(*mut c_void);
    #[repr(C)]
    struct Unknown {
        qi: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }
    impl Drop for ComPtr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: gültiger COM-Zeiger; erster Eintrag des Objekts ist die vtable.
                unsafe { ((**(self.0 as *mut *const Unknown)).release)(self.0) };
            }
        }
    }

    // IWSCProductList / IWscProduct (iwscapi.h) – beide erben von IDispatch
    // (3 IUnknown- + 4 IDispatch-Einträge, danach die eigenen Methoden).
    #[repr(C)]
    struct ProductListVtbl {
        base: [usize; 7],
        initialize: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
        get_count: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
        get_item: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    }
    #[repr(C)]
    struct ProductVtbl {
        base: [usize; 7],
        get_product_name: unsafe extern "system" fn(*mut c_void, *mut *const u16) -> HRESULT,
        get_product_state: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
        get_signature_status: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT,
    }
    const CLSID_WSC_PRODUCT_LIST: GUID = GUID::from_u128(0x17072f7b_9abe_4a74_a261_1eb76b55107a);
    const IID_IWSC_PRODUCT_LIST: GUID = GUID::from_u128(0x722a338c_6e8e_4e72_ac27_1417fb0c81c2);

    fn products(provider: i32) -> Vec<Product> {
        use windows_sys::Win32::Foundation::{SysFreeString, SysStringLen};
        use windows_sys::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: Ausgabezeiger wird beschrieben; Freigabe über ComPtr.
        let hr = unsafe { CoCreateInstance(&CLSID_WSC_PRODUCT_LIST, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_IWSC_PRODUCT_LIST, &mut raw) };
        if hr < 0 || raw.is_null() {
            return Vec::new();
        }
        let list = ComPtr(raw);
        // SAFETY: list.0 ist ein IWSCProductList; vtable-Layout laut iwscapi.h.
        let vt = unsafe { &**(list.0 as *mut *const ProductListVtbl) };
        let mut count = 0i32;
        // SAFETY: gültiger Zeiger, Ausgaben werden beschrieben.
        if unsafe { (vt.initialize)(list.0, provider as u32) } < 0 || unsafe { (vt.get_count)(list.0, &mut count) } < 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for i in 0..count.clamp(0, 16) as u32 {
            let mut item: *mut c_void = std::ptr::null_mut();
            // SAFETY: Index im gemeldeten Bereich.
            if unsafe { (vt.get_item)(list.0, i, &mut item) } < 0 || item.is_null() {
                continue;
            }
            let item = ComPtr(item);
            // SAFETY: item.0 ist ein IWscProduct.
            let pv = unsafe { &**(item.0 as *mut *const ProductVtbl) };
            let mut bstr: *const u16 = std::ptr::null();
            // SAFETY: BSTR wird beschrieben und unten freigegeben.
            let name = if unsafe { (pv.get_product_name)(item.0, &mut bstr) } >= 0 && !bstr.is_null() {
                // SAFETY: gültiger BSTR, Länge von SysStringLen.
                let len = unsafe { SysStringLen(bstr) }.min(256) as usize;
                let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(bstr, len) });
                // SAFETY: BSTR stammt von der Schnittstelle.
                unsafe { SysFreeString(bstr) };
                s.trim().to_string()
            } else {
                continue;
            };
            let (mut state, mut sig) = (-1i32, -1i32);
            // SAFETY: Ausgaben werden beschrieben.
            unsafe { (pv.get_product_state)(item.0, &mut state) };
            let up_to_date = if provider == ANTIVIRUS && unsafe { (pv.get_signature_status)(item.0, &mut sig) } >= 0 { Some(sig == 1) } else { None };
            if !name.is_empty() {
                out.push(Product { name, state, up_to_date });
            }
        }
        out
    }

    pub fn provider(provider: i32) -> (Option<Health>, Vec<Product>) {
        use windows_sys::Win32::System::SecurityCenter::WscGetSecurityProviderHealth;
        let _com = Com::init();
        let mut h = 0i32;
        // SAFETY: einfacher Aufruf, h wird beschrieben.
        let health = if unsafe { WscGetSecurityProviderHealth(provider as u32, &mut h) } >= 0 { Health::from_raw(h) } else { None };
        (health, products(provider))
    }

    #[repr(C)]
    struct PropertyStoreVtbl {
        qi: usize,
        add_ref: usize,
        release: usize,
        get_count: usize,
        get_at: usize,
        get_value: unsafe extern "system" fn(*mut c_void, *const windows_sys::Win32::Foundation::PROPERTYKEY, *mut RawPropVariant) -> HRESULT,
    }
    /// PROPVARIANT (24 Byte auf x64): vt @0, Wert ab @8.
    #[repr(C)]
    struct RawPropVariant {
        vt: u16,
        reserved: [u16; 3],
        data: [u64; 2],
    }
    const IID_IPROPERTY_STORE: GUID = GUID::from_u128(0x886d8eeb_8cf2_4446_8d02_cdba1dbdcf99);

    /// `System.Volume.BitLockerProtection` des Laufwerks (z. B. "C:"). None = nicht verfügbar.
    pub fn bitlocker_shell(letter: &str) -> Option<i32> {
        use windows_sys::Win32::Foundation::PROPERTYKEY;
        use windows_sys::Win32::System::Com::StructuredStorage::PropVariantClear;
        use windows_sys::Win32::UI::Shell::PropertiesSystem::{PSGetPropertyKeyFromName, SHGetPropertyStoreFromParsingName, GPS_DEFAULT};
        let _com = Com::init();
        let _guard = crate::winutil::NoErrorDialogs::new();
        let mut key = PROPERTYKEY { fmtid: GUID::from_u128(0), pid: 0 };
        let name = wide("System.Volume.BitLockerProtection");
        // SAFETY: Name nullterminiert, key wird beschrieben.
        if unsafe { PSGetPropertyKeyFromName(name.as_ptr(), &mut key) } < 0 {
            return None;
        }
        let path = wide(&format!("{letter}\\"));
        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: Pfad nullterminiert; Freigabe über ComPtr.
        let hr = unsafe { SHGetPropertyStoreFromParsingName(path.as_ptr(), std::ptr::null_mut(), GPS_DEFAULT, &IID_IPROPERTY_STORE, &mut raw) };
        if hr < 0 || raw.is_null() {
            return None;
        }
        let store = ComPtr(raw);
        // SAFETY: store.0 ist ein IPropertyStore.
        let vt = unsafe { &**(store.0 as *mut *const PropertyStoreVtbl) };
        let mut pv = RawPropVariant { vt: 0, reserved: [0; 3], data: [0; 2] };
        // SAFETY: key und pv gültig.
        let hr = unsafe { (vt.get_value)(store.0, &key, &mut pv) };
        // VT_I4 = 3, VT_UI4 = 19, VT_INT = 22, VT_UINT = 23
        let value = if hr >= 0 && matches!(pv.vt, 3 | 19 | 22 | 23) { Some((pv.data[0] & 0xFFFF_FFFF) as u32 as i32) } else { None };
        // SAFETY: pv stammt von GetValue; PROPVARIANT hat dasselbe Layout.
        unsafe { PropVariantClear(&mut pv as *mut RawPropVariant as *mut _) };
        value.filter(|&v| v > 0)
    }
}

#[cfg(not(windows))]
mod sys {
    use super::{Health, Product};
    pub const ANTIVIRUS: i32 = 4;
    pub const FIREWALL: i32 = 1;
    pub fn provider(_p: i32) -> (Option<Health>, Vec<Product>) {
        (None, Vec::new())
    }
    pub fn bitlocker_shell(_letter: &str) -> Option<i32> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn av(name: &str, state: i32, up: bool) -> Product {
        Product { name: name.into(), state, up_to_date: Some(up) }
    }

    #[test]
    fn virenschutz() {
        let ok = eval_antivirus(Some(Health::Good), &[av("Microsoft Defender Antivirus", 0, true)]);
        assert_eq!(ok.status, Status::Good);
        assert_eq!(ok.value, "Microsoft Defender Antivirus");
        assert_eq!(eval_antivirus(Some(Health::Snooze), &[]).status, Status::Hint);
        let none = eval_antivirus(Some(Health::Poor), &[av("Norton", 3, false)]);
        assert_eq!(none.status, Status::Problem);
        assert_eq!(none.value, "kein aktiver Virenschutz");
        let old = eval_antivirus(Some(Health::Poor), &[av("ESET", 0, false)]);
        assert!(old.value.contains("veraltet"));
        assert_eq!(eval_antivirus(Some(Health::NotMonitored), &[]).status, Status::Unknown);
        assert_eq!(eval_antivirus(None, &[]).status, Status::Unknown);
        assert!(none.steps.iter().any(|s| s == IT_HINT));
        assert_eq!(Health::from_raw(9), None);
    }

    #[test]
    fn firewall_zustaende() {
        assert_eq!(eval_firewall(Some(Health::Good), &[]).status, Status::Good);
        assert_eq!(eval_firewall(Some(Health::Poor), &[]).status, Status::Problem);
        assert_eq!(eval_firewall(Some(Health::Snooze), &[]).status, Status::Hint);
        assert_eq!(eval_firewall(None, &[]).status, Status::Unknown);
    }

    #[test]
    fn verschluesselung() {
        assert_eq!(eval_bitlocker("C:", Some(bl::ON)).status, Status::Good);
        assert_eq!(eval_bitlocker("C:", Some(bl::ENCRYPTING)).status, Status::Good);
        for c in [bl::OFF, bl::DECRYPTING, bl::SUSPENDED, bl::WAITING] {
            let f = eval_bitlocker("C:", Some(c));
            assert_eq!(f.status, Status::Hint, "{c}");
            assert!(f.steps.iter().any(|s| s == IT_HINT));
        }
        assert_eq!(eval_bitlocker("C:", None).status, Status::Unknown);
        assert_eq!(eval_bitlocker("C:", Some(77)).status, Status::Unknown);
        // nie ein Schlüssel in den Texten – nur der Hinweis, ihn aufzubewahren
        let f = eval_bitlocker("C:", Some(bl::OFF));
        assert!(!f.value.contains('-') || f.value.len() < 40);
    }

    #[test]
    fn cim_status() {
        assert_eq!(parse_cim("1|1\r\n"), Some(bl::ON));
        assert_eq!(parse_cim("0|1"), Some(bl::SUSPENDED));
        assert_eq!(parse_cim("0|0"), Some(bl::OFF));
        assert_eq!(parse_cim("0|2"), Some(bl::ENCRYPTING));
        assert_eq!(parse_cim("1|3"), Some(bl::DECRYPTING));
        assert_eq!(parse_cim("none"), None);
        assert_eq!(parse_cim("x|y"), None);
        assert_eq!(parse_cim(""), None);
    }

    #[test]
    fn secure_boot_und_tpm() {
        assert_eq!(eval_secure_boot(false, &Val::ok("on".into())).status, Status::Good);
        assert_eq!(eval_secure_boot(false, &Val::ok("off".into())).status, Status::Hint);
        let legacy = eval_secure_boot(true, &Val::ok("unsupported".into()));
        assert_eq!(legacy.status, Status::Hint);
        assert!(legacy.value.contains("Legacy"));
        let tpm = |present, v: &str| eval_tpm(&Val::ok(Tpm { present, version: v.into(), ready: true })).status;
        assert_eq!(tpm(true, "2.0"), Status::Good);
        assert_eq!(tpm(true, "1.2"), Status::Hint);
        assert_eq!(tpm(false, ""), Status::Hint);
        assert_eq!(tpm(true, ""), Status::Unknown);
        let missing = eval_tpm(&Val::ok(Tpm { present: false, version: String::new(), ready: false }));
        assert!(missing.steps[0].contains("PTT") && missing.steps[0].contains("fTPM"));
    }
}
