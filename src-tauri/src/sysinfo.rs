//! Modul Infos → Reiter „System“: Gerät, Firmware, Windows, Benutzer, Region.
//! Nur lesen – nichts wird geändert. Jeder Wert ist ein `Val` (Fehler einzeln).
//!
//! Datenquellen (alle ohne Adminrechte):
//! * Gerät, Mainboard, BIOS, Gehäuse: SMBIOS-Rohtabelle (`smbios.rs`)
//! * Startmodus: `GetFirmwareType` · Secure Boot: Registry `…\SecureBoot\State`
//! * TPM: `Tbsi_GetDeviceInfo` (tbs.dll); „bereit“ = TBS-Verbindung lässt sich öffnen
//! * Installationsdatum: Registry `InstallDate` · Laufzeit: `GetTickCount64`
//! * Schnellstart: Registry `HiberbootEnabled`
//! * Aktivierung, Lizenzart, letzte 5 Zeichen: Software-Licensing-API (slc.dll).
//!   Der vollständige Produktschlüssel wird NIE gelesen (die API liefert nur „PartialProductKey“).
//! * Benutzer: `GetUserNameExW`, Gruppe Administratoren aus dem Token
//! * Domäne/Arbeitsgruppe: `NetGetJoinInformation`; Entra ID (Azure AD): `NetGetAadJoinInformation`
//!   (netapi32, ab Windows 10 – trotzdem dynamisch geladen, fehlt sie, bleibt es bei Domäne/Arbeitsgruppe)
//! * Sprache, Region, Zeitzone, Tastatur: Locale-API und Registry (HKCU\Keyboard Layout);
//!   aktives Layout über `GetKeyboardLayout` des Vordergrund-Fensters

use crate::val::{self, Val};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub manufacturer: Val<String>,
    /// Anzeigename, z. B. "ThinkPad E14 Gen 5"
    pub model: Val<String>,
    /// Typnummer, falls sie vom Anzeigenamen abweicht (Lenovo: "21JK0047GE")
    pub model_code: Option<String>,
    pub serial: Val<String>,
    pub chassis: Val<String>,
    /// tragbares Gerät (Notebook, Tablet …) – für das Symbol in der Übersicht
    pub portable: bool,
    pub board_manufacturer: Val<String>,
    pub board_model: Val<String>,
    pub bios_vendor: Val<String>,
    pub bios_version: Val<String>,
    /// "YYYY-MM-DD"
    pub bios_date: Val<String>,
    /// "UEFI" oder "Legacy (BIOS)"
    pub boot_mode: Val<String>,
    /// "on" | "off" | "unsupported"
    pub secure_boot: Val<String>,
    pub tpm: Val<Tpm>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tpm {
    /// false = kein TPM gefunden
    pub present: bool,
    /// "2.0", "1.2" oder leer
    pub version: String,
    /// TBS-Verbindung klappt (TPM aktiv und von Windows nutzbar)
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsInfo {
    /// Unix-Sekunden (Achtung: Funktionsupdates setzen das Datum neu)
    pub install_date: Val<i64>,
    /// Unix-Sekunden
    pub boot_time: Val<i64>,
    pub uptime_sec: Val<u64>,
    /// Schnellstart an → Herunterfahren zählt nicht als Neustart
    pub fast_startup: Option<bool>,
    /// "activated" | "notification" | "grace" | "notActivated"
    pub activation: Val<String>,
    /// "OEM" | "Retail" | "Volumen" | Rohtext
    pub license: Val<String>,
    /// genau die letzten 5 Zeichen des Schlüssels
    pub partial_key: Val<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    pub computer_name: String,
    pub user_name: Val<String>,
    /// Benutzer ist Mitglied der Gruppe Administratoren (auch wenn Sys-Conf nicht erhöht läuft)
    pub admin_member: Val<bool>,
    /// Sys-Conf läuft gerade mit Adminrechten
    pub elevated: bool,
    /// "domain" | "workgroup" | "none" | "entra" (nur Entra ID) | "hybrid" (Domäne + Entra ID)
    pub join_type: Val<String>,
    pub join_name: Val<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionInfo {
    pub ui_language: Val<String>,
    pub format: Val<String>,
    pub time_zone: Val<String>,
    /// installierte Layouts, erstes = Standard
    pub keyboards: Val<Vec<String>>,
    /// gerade aktives Layout (Vordergrund-Fenster)
    pub keyboard_active: Val<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub device: Device,
    pub windows: WindowsInfo,
    pub user: UserInfo,
    pub region: RegionInfo,
}

/// Anzeigename und Typnummer. Lenovo schreibt die Typnummer ins Feld „Product“
/// ("21JK0047GE") und den Namen ins Feld „Version“ ("ThinkPad E14 Gen 5").
pub fn model_name(manufacturer: Option<&str>, product: Option<&str>, version: Option<&str>) -> (Option<String>, Option<String>) {
    let usable = |s: Option<&str>| s.map(val::clean).filter(|s| !val::is_placeholder(s));
    let lenovo = manufacturer.is_some_and(|m| m.to_lowercase().contains("lenovo"));
    match (lenovo, usable(version), usable(product)) {
        (true, Some(v), Some(p)) if v != p => (Some(v), Some(p)),
        (true, Some(v), None) => (Some(v), None),
        _ => (product.map(val::clean), None),
    }
}

/// Kanal der Lizenz ("OEM:DM", "Retail", "Volume:MAK" …) → kurze Lizenzart.
pub fn license_kind(channel: &str) -> String {
    let c = channel.trim();
    let l = c.to_lowercase();
    if l.starts_with("oem") {
        "OEM".into()
    } else if l.starts_with("retail") {
        "Retail".into()
    } else if l.starts_with("volume") {
        "Volumen".into()
    } else {
        c.to_string()
    }
}

/// Nur exakt 5 Buchstaben/Ziffern sind ein gültiger Teilschlüssel – alles andere
/// wird verworfen (nie mehr vom Schlüssel zeigen als die letzten 5 Zeichen).
pub fn check_partial_key(raw: &str) -> Option<String> {
    let k = raw.trim();
    (k.chars().count() == 5 && k.chars().all(|c| c.is_ascii_alphanumeric())).then(|| k.to_uppercase())
}

/// Ergebnis von `NetGetAadJoinInformation`.
#[derive(Debug, Clone, PartialEq)]
pub enum AadJoin {
    /// nicht an Entra ID angebunden (oder nur „Arbeits- oder Schulkonto“ hinzugefügt)
    None,
    /// Gerät ist an Entra ID angebunden; Name des Mandanten, falls bekannt
    Joined { tenant: Option<String> },
    /// Abfrage nicht möglich (Funktion fehlt, Fehler) – dann gilt nur Domäne/Arbeitsgruppe
    Unknown,
}

/// Domäne/Arbeitsgruppe und Entra ID zusammenführen → (Art, Name).
/// Art: "domain" | "workgroup" | "none" | "entra" | "hybrid".
/// Hybrid = klassische Domäne UND Entra ID (typisch in Firmen mit eigenem AD).
pub fn combine_join(net_kind: &str, net_name: Option<&str>, aad: &AadJoin) -> (String, Option<String>) {
    let net_name = net_name.map(str::trim).filter(|s| !s.is_empty());
    match aad {
        AadJoin::Joined { tenant } => {
            let tenant = tenant.as_deref().map(str::trim).filter(|s| !s.is_empty());
            if net_kind == "domain" {
                let name = match (net_name, tenant) {
                    (Some(d), Some(t)) => Some(format!("{d} · {t}")),
                    (Some(d), None) => Some(d.to_string()),
                    (None, t) => t.map(str::to_string),
                };
                ("hybrid".into(), name)
            } else {
                ("entra".into(), tenant.map(str::to_string))
            }
        }
        AadJoin::None | AadJoin::Unknown => (net_kind.to_string(), net_name.map(str::to_string)),
    }
}

/// Wohin zeigt ein HKL (Handle eines Tastaturlayouts)?
#[derive(Debug, Clone, PartialEq)]
pub enum KlidRef {
    /// direkt ein KLID ("00000807")
    Klid(String),
    /// Varianten-Layout: Wert „Layout Id“ in HKLM\…\Keyboard Layouts\<KLID> suchen
    LayoutId(u16),
}

/// HKL → KLID. Unteres Wort = Sprache, oberes Wort = Gerät/Layout:
/// * oberes Wort 0 oder gleich der Sprache → KLID = Sprache ("00000807")
/// * oberes Wort 0xFxxx → Varianten-Layout mit „Layout Id“ xxx (z. B. US-International)
/// * sonst → das obere Wort ist selbst das Layout (Sprache Deutsch mit US-Layout: "00000409")
pub fn klid_from_hkl(hkl: usize) -> KlidRef {
    let lang = (hkl & 0xFFFF) as u16;
    let device = ((hkl >> 16) & 0xFFFF) as u16;
    if device & 0xF000 == 0xF000 {
        KlidRef::LayoutId(device & 0x0FFF)
    } else if device == 0 {
        KlidRef::Klid(format!("{lang:08X}"))
    } else {
        KlidRef::Klid(format!("{device:08X}"))
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn device() -> Device {
    let na = |why: &str| Val::na(why);
    let (boot_mode, legacy) = imp::boot_mode();
    let secure_boot = imp::secure_boot(legacy);
    let tpm = imp::tpm();
    let t = match crate::smbios::cached() {
        Ok(t) => t,
        Err(e) => {
            return Device {
                manufacturer: na(&e),
                model: na(&e),
                model_code: None,
                serial: na(&e),
                chassis: na(&e),
                portable: false,
                board_manufacturer: na(&e),
                board_model: na(&e),
                bios_vendor: na(&e),
                bios_version: na(&e),
                bios_date: na(&e),
                boot_mode,
                secure_boot,
                tpm,
            }
        }
    };
    let sys = crate::smbios::system(t);
    let board = crate::smbios::board(t);
    let bios = crate::smbios::bios(t);
    let chassis = crate::smbios::chassis(t);
    const MISSING: &str = "Die Firmware liefert diesen Wert nicht.";
    let (model, model_code) = model_name(sys.manufacturer.as_deref(), sys.product.as_deref(), sys.version.as_deref());
    // Seriennummer: System, sonst Gehäuse (manche Hersteller tragen sie nur dort ein)
    let mut serial = val::text(sys.serial.as_deref(), MISSING);
    if !matches!(serial, Val::Ok { .. }) {
        if let Val::Ok { v } = val::text(chassis.serial.as_deref(), MISSING) {
            serial = Val::ok(v);
        }
    }
    Device {
        manufacturer: val::text(sys.manufacturer.as_deref(), MISSING),
        model: val::text(model.as_deref(), MISSING),
        model_code,
        serial,
        chassis: match chassis.kind {
            Some(k) => crate::smbios::chassis_label(k).map(|s| Val::ok(s.to_string())).unwrap_or(Val::Empty { raw: format!("Typ {k}") }),
            None => na(MISSING),
        },
        portable: chassis.kind.is_some_and(crate::smbios::chassis_is_portable),
        board_manufacturer: val::text(board.manufacturer.as_deref(), MISSING),
        board_model: val::text(board.product.as_deref(), MISSING),
        bios_vendor: val::text(bios.vendor.as_deref(), MISSING),
        bios_version: val::text(bios.version.as_deref(), MISSING),
        bios_date: match bios.date.as_deref() {
            Some(d) => crate::smbios::bios_date_iso(d).map(Val::ok).unwrap_or(Val::Empty { raw: d.to_string() }),
            None => na(MISSING),
        },
        boot_mode,
        secure_boot,
        tpm,
    }
}

fn windows() -> WindowsInfo {
    let uptime = imp::uptime_sec();
    let (activation, license, partial_key) = imp::activation();
    WindowsInfo {
        install_date: imp::install_date(),
        boot_time: uptime.clone().map(|u| now_unix() - u as i64),
        uptime_sec: uptime,
        fast_startup: imp::fast_startup(),
        activation,
        license,
        partial_key,
    }
}

fn user() -> UserInfo {
    let (join_type, join_name) = match imp::join() {
        (Val::Ok { v: kind }, name) => {
            let (kind, joined_name) = combine_join(&kind, name.value().map(String::as_str), &imp::aad_join());
            let name = match joined_name {
                Some(n) => Val::ok(n),
                // kein Name: bisherigen Zustand behalten (z. B. „nicht verfügbar“ mit Grund)
                None if kind == "entra" => Val::na("Windows nennt den Namen der Organisation nicht."),
                None => name,
            };
            (Val::ok(kind), name)
        }
        other => other,
    };
    UserInfo {
        computer_name: crate::system::get_hostname(),
        user_name: imp::user_name(),
        admin_member: imp::admin_member(),
        elevated: crate::system::is_admin(),
        join_type,
        join_name,
    }
}

fn region() -> RegionInfo {
    RegionInfo {
        ui_language: imp::ui_language(),
        format: imp::format_locale(),
        time_zone: imp::time_zone(),
        keyboards: imp::keyboards(),
        keyboard_active: imp::keyboard_active(),
    }
}

pub fn read() -> SystemInfo {
    SystemInfo { device: device(), windows: windows(), user: user(), region: region() }
}

#[tauri::command]
pub async fn info_system() -> Result<SystemInfo, String> {
    crate::blocking(|| Ok(read())).await
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub(crate) mod imp {
    use super::{check_partial_key, license_kind, Tpm};
    use crate::val::Val;
    use crate::winreg::{read_dword, read_string, RegKey, Root};
    use crate::winutil::{from_wide, from_wide_ptr, wide};
    use std::ffi::c_void;

    const NA_READ: &str = "Windows liefert diesen Wert nicht.";

    pub fn boot_mode() -> (Val<String>, bool) {
        use windows_sys::Win32::System::SystemInformation::{FirmwareTypeBios, FirmwareTypeUefi, GetFirmwareType};
        let mut ft = 0;
        // SAFETY: einfacher Aufruf, ft wird beschrieben.
        if unsafe { GetFirmwareType(&mut ft) } == 0 {
            return (Val::na(NA_READ), false);
        }
        if ft == FirmwareTypeUefi {
            (Val::ok("UEFI".into()), false)
        } else if ft == FirmwareTypeBios {
            (Val::ok("Legacy (BIOS)".into()), true)
        } else {
            (Val::na("Unbekannter Firmware-Typ."), false)
        }
    }

    pub fn secure_boot(legacy: bool) -> Val<String> {
        if legacy {
            return Val::ok("unsupported".into());
        }
        match read_dword(Root::LocalMachine, r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled") {
            Ok(Some(1)) => Val::ok("on".into()),
            Ok(Some(_)) => Val::ok("off".into()),
            // Schlüssel fehlt = Firmware kennt kein Secure Boot
            Ok(None) | Err(_) => Val::ok("unsupported".into()),
        }
    }

    pub fn tpm() -> Val<Tpm> {
        use windows_sys::Win32::Foundation::TBS_E_TPM_NOT_FOUND;
        use windows_sys::Win32::System::TpmBaseServices::{
            Tbsi_Context_Create, Tbsi_GetDeviceInfo, Tbsip_Context_Close, TBS_CONTEXT_PARAMS, TBS_CONTEXT_PARAMS2,
            TBS_CONTEXT_VERSION_TWO, TBS_SUCCESS, TPM_DEVICE_INFO, TPM_VERSION_12, TPM_VERSION_20,
        };
        let mut info = TPM_DEVICE_INFO { structVersion: 0, tpmVersion: 0, tpmInterfaceType: 0, tpmImpRevision: 0 };
        // SAFETY: info ist so gross wie angegeben.
        let r = unsafe { Tbsi_GetDeviceInfo(std::mem::size_of::<TPM_DEVICE_INFO>() as u32, &mut info as *mut _ as *mut c_void) };
        if r == TBS_E_TPM_NOT_FOUND as u32 {
            return Val::ok(Tpm { present: false, version: String::new(), ready: false });
        }
        if r != TBS_SUCCESS {
            return Val::na(format!("TPM-Abfrage fehlgeschlagen (Code 0x{r:08X})."));
        }
        let version = match info.tpmVersion {
            TPM_VERSION_20 => "2.0",
            TPM_VERSION_12 => "1.2",
            _ => "",
        };
        // „Bereit“: Lässt sich eine TBS-Verbindung öffnen, ist das TPM aktiv und nutzbar.
        // (Der genaue Provisionierungsstatus „TpmReady“ bräuchte WMI und Adminrechte.)
        let mut params = TBS_CONTEXT_PARAMS2 { version: TBS_CONTEXT_VERSION_TWO, ..Default::default() };
        // Bits: requestRaw=1, includeTpm12=2, includeTpm20=4
        params.Anonymous.asUINT32 = 0b110;
        let mut ctx: *mut c_void = std::ptr::null_mut();
        // SAFETY: TBS_CONTEXT_PARAMS2 beginnt wie TBS_CONTEXT_PARAMS mit `version` – so verlangt es die API.
        let ready = unsafe { Tbsi_Context_Create(&params as *const _ as *const TBS_CONTEXT_PARAMS, &mut ctx) } == TBS_SUCCESS;
        if ready && !ctx.is_null() {
            // SAFETY: ctx stammt von Tbsi_Context_Create.
            unsafe { Tbsip_Context_Close(ctx) };
        }
        Val::ok(Tpm { present: true, version: version.into(), ready })
    }

    const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

    pub fn install_date() -> Val<i64> {
        match read_dword(Root::LocalMachine, CURRENT_VERSION, "InstallDate") {
            Ok(Some(v)) if v > 0 => Val::ok(i64::from(v)),
            Ok(_) => Val::na(NA_READ),
            Err(e) => Val::na(e),
        }
    }

    pub fn uptime_sec() -> Val<u64> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        // SAFETY: einfacher Aufruf. Zählt seit dem Start (auch Ruhezustand/Schnellstart).
        Val::ok(unsafe { GetTickCount64() } / 1000)
    }

    pub fn fast_startup() -> Option<bool> {
        read_dword(Root::LocalMachine, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled")
            .ok()
            .flatten()
            .map(|v| v == 1)
    }

    /// Software-Licensing-API: Status, Kanal, letzte 5 Zeichen.
    pub fn activation() -> (Val<String>, Val<String>, Val<String>) {
        use windows_sys::core::GUID;
        use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};
        use windows_sys::Win32::Security::Authentication::Identity::{
            SLClose, SLGetInstalledProductKeyIds, SLGetLicensingStatusInformation, SLGetPKeyInformation, SLIsGenuineLocal,
            SLOpen, SL_GEN_STATE_INVALID_LICENSE, SL_GEN_STATE_IS_GENUINE, SL_GEN_STATE_TAMPERED, SL_LICENSING_STATUS,
        };
        // Anwendungs-ID von Windows (feste, dokumentierte GUID)
        const WINDOWS_APP: GUID = GUID::from_u128(0x55c92734_d682_4d71_983e_d6ec3f16059f);

        struct Slc(*mut c_void);
        impl Drop for Slc {
            fn drop(&mut self) {
                // SAFETY: Handle von SLOpen, genau einmal geschlossen.
                unsafe { SLClose(self.0) };
            }
        }

        // Rückfall ohne Lizenzdetails: nur „echt/nicht echt“
        let genuine = || -> Val<String> {
            let mut state = 0;
            // SAFETY: einfacher Aufruf, state wird beschrieben.
            let hr = unsafe { SLIsGenuineLocal(&WINDOWS_APP, &mut state, std::ptr::null_mut()) };
            match (hr, state) {
                (0, SL_GEN_STATE_IS_GENUINE) => Val::ok("activated".into()),
                (0, SL_GEN_STATE_INVALID_LICENSE | SL_GEN_STATE_TAMPERED) => Val::ok("notActivated".into()),
                _ => Val::na("Der Aktivierungsstatus konnte nicht ermittelt werden."),
            }
        };
        let na_key = || Val::na("Die Lizenzdetails konnten nicht gelesen werden.");

        let mut raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: raw wird beschrieben; Handle wird über Slc geschlossen.
        if unsafe { SLOpen(&mut raw) } != 0 || raw.is_null() {
            return (genuine(), na_key(), na_key());
        }
        let slc = Slc(raw);

        // Status aller SKUs von Windows; die mit installiertem Schlüssel ist meist die einzige ≠ 0
        let mut count = 0u32;
        let mut list: *mut SL_LICENSING_STATUS = std::ptr::null_mut();
        // SAFETY: Ausgabezeiger werden beschrieben, Speicher gibt LocalFree frei.
        let hr = unsafe { SLGetLicensingStatusInformation(slc.0, &WINDOWS_APP, std::ptr::null(), std::ptr::null(), &mut count, &mut list) };
        if hr != 0 || list.is_null() {
            return (genuine(), na_key(), na_key());
        }
        // In eigenen Speicher kopieren, dann freigeben
        let entries: Vec<(GUID, i32)> = (0..count.min(1000) as usize)
            // SAFETY: list zeigt auf `count` Einträge (laut API); addr_of + read_unaligned ist konservativ.
            .map(|i| unsafe {
                let p = list.add(i);
                (std::ptr::read_unaligned(std::ptr::addr_of!((*p).SkuId)), std::ptr::read_unaligned(std::ptr::addr_of!((*p).eStatus)))
            })
            .collect();
        // SAFETY: Puffer stammt von der SL-API.
        unsafe { LocalFree(list as HLOCAL) };

        // Rangfolge: aktiviert > Benachrichtigung > Kulanzzeit > nicht lizenziert
        let rank = |s: i32| match s {
            1 => 0,
            3 => 1,
            2 => 2,
            _ => 3,
        };
        let mut sorted = entries.clone();
        sorted.sort_by_key(|e| rank(e.1));
        let status = match sorted.first().map(|e| e.1) {
            Some(1) => Val::ok("activated".to_string()),
            Some(3) => Val::ok("notification".into()),
            Some(2) => Val::ok("grace".into()),
            Some(_) => Val::ok("notActivated".into()),
            None => genuine(),
        };

        // Schlüssel-ID der ersten SKU mit installiertem Schlüssel (in Rang-Reihenfolge)
        let key_id = sorted.iter().take(300).find_map(|(sku, _)| {
            let mut n = 0u32;
            let mut ids: *mut GUID = std::ptr::null_mut();
            // SAFETY: Ausgabezeiger werden beschrieben; Speicher mit LocalFree freigeben.
            let hr = unsafe { SLGetInstalledProductKeyIds(slc.0, sku, &mut n, &mut ids) };
            if hr != 0 || ids.is_null() {
                return None;
            }
            // SAFETY: bei n > 0 zeigt ids auf mindestens einen Eintrag.
            let first = if n > 0 { Some(unsafe { std::ptr::read_unaligned(ids) }) } else { None };
            // SAFETY: Puffer stammt von der SL-API.
            unsafe { LocalFree(ids as HLOCAL) };
            first
        });
        let Some(key_id) = key_id else {
            return (status, Val::na("Kein Produktschlüssel installiert."), Val::na("Kein Produktschlüssel installiert."));
        };
        let info = |name: &str| -> Option<String> {
            let name_w = wide(name);
            let (mut ty, mut cb) = (0, 0u32);
            let mut buf: *mut u8 = std::ptr::null_mut();
            // SAFETY: Ausgabezeiger werden beschrieben; Speicher mit LocalFree freigeben.
            let hr = unsafe { SLGetPKeyInformation(slc.0, &key_id, name_w.as_ptr(), &mut ty, &mut cb, &mut buf) };
            if hr != 0 || buf.is_null() {
                return None;
            }
            let len = (cb as usize / 2).min(256);
            // SAFETY: buf ist `cb` Bytes gross (UTF-16-Text).
            let text = unsafe { from_wide(std::slice::from_raw_parts(buf as *const u16, len)) };
            // SAFETY: Puffer stammt von der SL-API.
            unsafe { LocalFree(buf as HLOCAL) };
            Some(text)
        };
        let license = info("Channel").map(|c| Val::ok(license_kind(&c))).unwrap_or_else(na_key);
        // Nur „PartialProductKey“ (5 Zeichen) – den vollständigen Schlüssel liefert diese API nicht.
        let partial = info("PartialProductKey").and_then(|k| check_partial_key(&k)).map(Val::ok).unwrap_or_else(na_key);
        (status, license, partial)
    }

    /// Ist eine bestimmte Lizenz (SKU/Aktivierungs-ID) installiert und lizenziert?
    /// None = nicht installiert bzw. nicht abfragbar. Für die ESU-Erkennung (Checks).
    pub fn sku_licensed(sku: u128) -> Option<bool> {
        use windows_sys::core::GUID;
        use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};
        use windows_sys::Win32::Security::Authentication::Identity::{SLClose, SLGetLicensingStatusInformation, SLOpen, SL_LICENSING_STATUS};
        const WINDOWS_APP: GUID = GUID::from_u128(0x55c92734_d682_4d71_983e_d6ec3f16059f);
        let sku = GUID::from_u128(sku);
        let mut h: *mut c_void = std::ptr::null_mut();
        // SAFETY: h wird beschrieben und unten geschlossen.
        if unsafe { SLOpen(&mut h) } != 0 || h.is_null() {
            return None;
        }
        let mut count = 0u32;
        let mut list: *mut SL_LICENSING_STATUS = std::ptr::null_mut();
        // SAFETY: Ausgabezeiger werden beschrieben, Speicher gibt LocalFree frei.
        let hr = unsafe { SLGetLicensingStatusInformation(h, &WINDOWS_APP, &sku, std::ptr::null(), &mut count, &mut list) };
        let result = if hr != 0 || list.is_null() || count == 0 {
            None
        } else {
            // SAFETY: mindestens ein Eintrag (count > 0).
            let status = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*list).eStatus)) };
            Some(status == 1)
        };
        if !list.is_null() {
            // SAFETY: Puffer stammt von der SL-API.
            unsafe { LocalFree(list as HLOCAL) };
        }
        // SAFETY: Handle von SLOpen.
        unsafe { SLClose(h) };
        result
    }

    pub fn user_name() -> Val<String> {
        use windows_sys::Win32::Security::Authentication::Identity::{GetUserNameExW, NameSamCompatible};
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        // SAFETY: buf hat `len` Zeichen Platz.
        if unsafe { GetUserNameExW(NameSamCompatible, buf.as_mut_ptr(), &mut len) } {
            return Val::ok(from_wide(&buf));
        }
        std::env::var("USERNAME").map(Val::ok).unwrap_or_else(|_| Val::na(NA_READ))
    }

    /// Ist der Benutzer Mitglied der Administratoren? Mit UAC steht die Gruppe im
    /// (gefilterten) Token als „nur zum Verweigern“ – sie ist trotzdem da.
    pub fn admin_member() -> Val<bool> {
        use windows_sys::Win32::Foundation::HANDLE;
        use windows_sys::Win32::Security::{
            CreateWellKnownSid, EqualSid, GetTokenInformation, TokenGroups, WinBuiltinAdministratorsSid, SECURITY_MAX_SID_SIZE,
            SID_AND_ATTRIBUTES, TOKEN_GROUPS, TOKEN_QUERY,
        };
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        let mut token: HANDLE = std::ptr::null_mut();
        // SAFETY: Standardaufruf; der Handle wird über OwnedHandle geschlossen.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return Val::na(NA_READ);
        }
        let Some(token) = crate::winutil::OwnedHandle::new(token) else { return Val::na(NA_READ) };
        let mut len = 0u32;
        // SAFETY: erster Aufruf fragt nur die Grösse ab.
        unsafe { GetTokenInformation(token.0, TokenGroups, std::ptr::null_mut(), 0, &mut len) };
        if len == 0 || len > 1 << 20 {
            return Val::na(NA_READ);
        }
        // u64-Puffer = sauber ausgerichtet für TOKEN_GROUPS
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        // SAFETY: buf ist mindestens `len` Bytes gross.
        if unsafe { GetTokenInformation(token.0, TokenGroups, buf.as_mut_ptr().cast(), len, &mut len) } == 0 {
            return Val::na(NA_READ);
        }
        let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
        let mut sid_len = sid.len() as u32;
        // SAFETY: sid hat `sid_len` Bytes Platz.
        if unsafe { CreateWellKnownSid(WinBuiltinAdministratorsSid, std::ptr::null_mut(), sid.as_mut_ptr().cast(), &mut sid_len) } == 0 {
            return Val::na(NA_READ);
        }
        let groups = buf.as_ptr() as *const TOKEN_GROUPS;
        // SAFETY: Puffer enthält ein TOKEN_GROUPS; die Länge des Arrays prüfen wir gegen `len`.
        let count = unsafe { std::ptr::read_unaligned(std::ptr::addr_of!((*groups).GroupCount)) } as usize;
        let first = unsafe { std::ptr::addr_of!((*groups).Groups) } as *const SID_AND_ATTRIBUTES;
        let header = first as usize - groups as usize;
        let max = (len as usize).saturating_sub(header) / std::mem::size_of::<SID_AND_ATTRIBUTES>();
        let found = (0..count.min(max)).any(|i| {
            // SAFETY: i < max liegt innerhalb des Puffers.
            let g = unsafe { std::ptr::read_unaligned(first.add(i)) };
            !g.Sid.is_null() && unsafe { EqualSid(g.Sid, sid.as_mut_ptr().cast()) } != 0
        });
        Val::ok(found)
    }

    pub fn join() -> (Val<String>, Val<String>) {
        use windows_sys::Win32::NetworkManagement::NetManagement::{
            NetApiBufferFree, NetGetJoinInformation, NetSetupDomainName, NetSetupUnjoined, NetSetupWorkgroupName,
        };
        let mut name: *mut u16 = std::ptr::null_mut();
        let mut status = 0;
        // SAFETY: Ausgabezeiger werden beschrieben; Puffer gibt NetApiBufferFree frei.
        let r = unsafe { NetGetJoinInformation(std::ptr::null(), &mut name, &mut status) };
        if r != 0 {
            return (Val::na(format!("Abfrage fehlgeschlagen (Fehler {r}).")), Val::na(NA_READ));
        }
        // SAFETY: name ist null oder ein nullterminierter String der API.
        let text = unsafe { from_wide_ptr(name) };
        if !name.is_null() {
            // SAFETY: Puffer stammt von NetGetJoinInformation.
            unsafe { NetApiBufferFree(name as *const c_void) };
        }
        let kind = if status == NetSetupDomainName {
            "domain"
        } else if status == NetSetupWorkgroupName {
            "workgroup"
        } else if status == NetSetupUnjoined {
            "none"
        } else {
            return (Val::na("Unbekannter Status."), Val::na(NA_READ));
        };
        let name = if text.is_empty() { Val::na(NA_READ) } else { Val::ok(text) };
        (Val::ok(kind.into()), name)
    }

    /// "de-CH" → "Deutsch (Schweiz) · de-CH"
    fn locale_label(name: &str) -> String {
        use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SLOCALIZEDDISPLAYNAME};
        let name_w = wide(name);
        let mut buf = [0u16; 128];
        // SAFETY: buf hat 128 Zeichen Platz.
        let n = unsafe { GetLocaleInfoEx(name_w.as_ptr(), LOCALE_SLOCALIZEDDISPLAYNAME, buf.as_mut_ptr(), buf.len() as i32) };
        let display = if n > 0 { from_wide(&buf) } else { String::new() };
        if display.is_empty() {
            name.to_string()
        } else {
            format!("{display} · {name}")
        }
    }

    pub fn ui_language() -> Val<String> {
        use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
        let mut buf = [0u16; 85];
        // SAFETY: einfacher Aufruf; buf hat 85 Zeichen (LOCALE_NAME_MAX_LENGTH).
        let n = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), buf.as_mut_ptr(), buf.len() as i32, 0) };
        if n <= 0 {
            return Val::na(NA_READ);
        }
        Val::ok(locale_label(&from_wide(&buf)))
    }

    pub fn format_locale() -> Val<String> {
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85];
        // SAFETY: buf hat 85 Zeichen.
        if unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) } <= 0 {
            return Val::na(NA_READ);
        }
        Val::ok(locale_label(&from_wide(&buf)))
    }

    pub fn time_zone() -> Val<String> {
        use windows_sys::Win32::System::Time::{GetDynamicTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION};
        // SAFETY: reines C-Struct, nullen ist gültig.
        let mut tz: DYNAMIC_TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: tz wird beschrieben.
        if unsafe { GetDynamicTimeZoneInformation(&mut tz) } == u32::MAX {
            return Val::na(NA_READ);
        }
        let key = from_wide(&tz.TimeZoneKeyName);
        // Anzeigetext wie in den Einstellungen, z. B. "(UTC+01:00) Amsterdam, Berlin, Bern …"
        let display = if key.is_empty() {
            None
        } else {
            read_string(Root::LocalMachine, &format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones\{key}"), "Display")
                .ok()
                .flatten()
        };
        match display {
            Some(d) if !d.is_empty() => Val::ok(d),
            _ => {
                let off = -tz.Bias;
                let name = from_wide(&tz.StandardName);
                Val::ok(format!("(UTC{}{:02}:{:02}) {name}", if off < 0 { '-' } else { '+' }, off.abs() / 60, off.abs() % 60))
            }
        }
    }

    /// Anzeigename eines KLID: lokalisiert ("@%SystemRoot%\system32\input.dll,-5011"),
    /// sonst englischer „Layout Text“, sonst der KLID selbst.
    fn layout_name(klid: &str) -> String {
        use windows_sys::Win32::UI::Shell::SHLoadIndirectString;
        let path = format!(r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts\{klid}");
        let Ok(key) = RegKey::open(Root::LocalMachine, &path) else {
            return klid.to_string();
        };
        let localized = key.string("Layout Display Name").and_then(|src| {
            let src_w = wide(&src);
            let mut buf = [0u16; 128];
            // SAFETY: buf hat 128 Zeichen Platz.
            let hr = unsafe { SHLoadIndirectString(src_w.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, std::ptr::null()) };
            (hr == 0).then(|| from_wide(&buf)).filter(|s| !s.is_empty())
        });
        localized.or_else(|| key.string("Layout Text")).unwrap_or_else(|| klid.to_string())
    }

    /// KLID: genau 8 Hex-Zeichen – sonst nicht als Registry-Pfad verwenden.
    fn is_klid(s: &str) -> bool {
        s.len() == 8 && s.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// Tastaturlayouts des Benutzers (HKCU\Keyboard Layout\Preload), erstes = Standard.
    pub fn keyboards() -> Val<Vec<String>> {
        let Ok(preload) = RegKey::open(Root::CurrentUser, r"Keyboard Layout\Preload") else {
            return Val::na(NA_READ);
        };
        let subst = RegKey::open(Root::CurrentUser, r"Keyboard Layout\Substitutes").ok();
        let mut out = Vec::new();
        for i in 1..=20 {
            let Some(mut klid) = preload.string(&i.to_string()) else { break };
            if let Some(s) = subst.as_ref().and_then(|k| k.string(&klid)) {
                klid = s;
            }
            if !is_klid(&klid) {
                continue;
            }
            let name = layout_name(&klid);
            if !out.contains(&name) {
                out.push(name);
            }
        }
        if out.is_empty() {
            Val::na(NA_READ)
        } else {
            Val::ok(out)
        }
    }

    /// Gerade aktives Layout: das des Vordergrund-Fensters (meist Sys-Conf selbst).
    /// Ohne Vordergrund-Fenster: das des eigenen Threads.
    pub fn keyboard_active() -> Val<String> {
        use super::{klid_from_hkl, KlidRef};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
        // SAFETY: einfache Abfragen ohne Puffer; null-Fenster ergibt Thread 0 = eigener Thread.
        let hkl = unsafe {
            let fg = GetForegroundWindow();
            let tid = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
            GetKeyboardLayout(tid)
        } as usize;
        if hkl == 0 {
            return Val::na(NA_READ);
        }
        let klid = match klid_from_hkl(hkl) {
            KlidRef::Klid(k) => Some(k),
            KlidRef::LayoutId(id) => {
                // Unterschlüssel mit passender „Layout Id“ suchen (z. B. "0001")
                let want = format!("{id:04x}");
                RegKey::open(Root::LocalMachine, r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts").ok().and_then(|all| {
                    all.subkeys().into_iter().filter(|k| is_klid(k)).find(|k| {
                        all.sub(k).ok().and_then(|sub| sub.string("Layout Id")).is_some_and(|v| v.trim().eq_ignore_ascii_case(&want))
                    })
                })
            }
        };
        match klid {
            Some(k) if is_klid(&k) => Val::ok(layout_name(&k)),
            _ => Val::na(NA_READ),
        }
    }

    /// Entra-ID-Anbindung (früher Azure AD). Die Funktion wird zur Laufzeit gesucht:
    /// fehlt sie, startet Sys-Conf trotzdem und zeigt nur Domäne/Arbeitsgruppe.
    pub fn aad_join() -> super::AadJoin {
        use super::AadJoin;
        use windows_sys::Win32::NetworkManagement::NetManagement::{DSREG_DEVICE_JOIN, DSREG_JOIN_INFO};
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
        type GetFn = unsafe extern "system" fn(*const u16, *mut *mut DSREG_JOIN_INFO) -> i32;
        type FreeFn = unsafe extern "system" fn(*const DSREG_JOIN_INFO);
        type RawFn = unsafe extern "system" fn() -> isize;
        let dll = wide("netapi32.dll");
        // SAFETY: nur aus System32 laden; netapi32 ist ohnehin geladen (NetGetJoinInformation),
        // das Handle wird nicht freigegeben (Referenzzähler, bleibt bis zum Ende geladen).
        let module = unsafe { LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if module.is_null() {
            return AadJoin::Unknown;
        }
        // SAFETY: Namen sind nullterminiertes ASCII; die Signaturen entsprechen lmjoin.h.
        let (get, free) = unsafe {
            (GetProcAddress(module, c"NetGetAadJoinInformation".as_ptr().cast()), GetProcAddress(module, c"NetFreeAadJoinInformation".as_ptr().cast()))
        };
        let (Some(get), Some(free)) = (get, free) else { return AadJoin::Unknown };
        // SAFETY: Funktionszeiger mit der dokumentierten Signatur.
        let (get, free): (GetFn, FreeFn) = unsafe { (std::mem::transmute::<RawFn, GetFn>(get), std::mem::transmute::<RawFn, FreeFn>(free)) };
        let mut info: *mut DSREG_JOIN_INFO = std::ptr::null_mut();
        // SAFETY: Mandant null = Anbindung des Geräts; info wird beschrieben und unten freigegeben.
        let hr = unsafe { get(std::ptr::null(), &mut info) };
        if hr < 0 {
            return AadJoin::Unknown;
        }
        if info.is_null() {
            return AadJoin::None; // S_OK ohne Daten = nicht angebunden (laut Doku)
        }
        // SAFETY: info zeigt auf eine gültige Struktur der API, bis free() aufgerufen wird.
        let result = unsafe {
            let i = &*info;
            if i.joinType == DSREG_DEVICE_JOIN {
                let tenant = from_wide_ptr(i.pszTenantDisplayName);
                let tenant = if tenant.trim().is_empty() { from_wide_ptr(i.pszIdpDomain) } else { tenant };
                AadJoin::Joined { tenant: Some(tenant).filter(|t| !t.trim().is_empty()) }
            } else {
                // DSREG_WORKPLACE_JOIN = nur „Arbeits- oder Schulkonto“ registriert – kein Beitritt
                AadJoin::None
            }
        };
        // SAFETY: gibt genau die Struktur frei, die get() geliefert hat.
        unsafe { free(info) };
        result
    }
}

#[cfg(not(windows))]
pub(crate) mod imp {
    use super::Tpm;
    use crate::val::Val;
    const ONLY: &str = "Nur unter Windows verfügbar.";
    pub fn boot_mode() -> (Val<String>, bool) {
        (Val::na(ONLY), false)
    }
    pub fn secure_boot(_legacy: bool) -> Val<String> {
        Val::na(ONLY)
    }
    pub fn tpm() -> Val<Tpm> {
        Val::na(ONLY)
    }
    pub fn install_date() -> Val<i64> {
        Val::na(ONLY)
    }
    pub fn uptime_sec() -> Val<u64> {
        Val::na(ONLY)
    }
    pub fn fast_startup() -> Option<bool> {
        None
    }
    pub fn activation() -> (Val<String>, Val<String>, Val<String>) {
        (Val::na(ONLY), Val::na(ONLY), Val::na(ONLY))
    }
    pub fn sku_licensed(_sku: u128) -> Option<bool> {
        None
    }
    pub fn user_name() -> Val<String> {
        std::env::var("USER").map(Val::ok).unwrap_or_else(|_| Val::na(ONLY))
    }
    pub fn admin_member() -> Val<bool> {
        Val::na(ONLY)
    }
    pub fn join() -> (Val<String>, Val<String>) {
        (Val::na(ONLY), Val::na(ONLY))
    }
    pub fn ui_language() -> Val<String> {
        Val::na(ONLY)
    }
    pub fn format_locale() -> Val<String> {
        Val::na(ONLY)
    }
    pub fn time_zone() -> Val<String> {
        Val::na(ONLY)
    }
    pub fn keyboards() -> Val<Vec<String>> {
        Val::na(ONLY)
    }
    pub fn keyboard_active() -> Val<String> {
        Val::na(ONLY)
    }
    pub fn aad_join() -> super::AadJoin {
        super::AadJoin::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modellname() {
        assert_eq!(
            model_name(Some("LENOVO"), Some("21JK0047GE"), Some("ThinkPad E14 Gen 5")),
            (Some("ThinkPad E14 Gen 5".into()), Some("21JK0047GE".into())),
            "Lenovo: Name steht in „Version“"
        );
        assert_eq!(model_name(Some("LENOVO"), Some("21JK0047GE"), Some("None")), (Some("21JK0047GE".into()), None));
        assert_eq!(model_name(Some("HP"), Some("HP EliteBook 840 G8"), Some("SBKPF")), (Some("HP EliteBook 840 G8".into()), None));
        assert_eq!(
            model_name(Some("To Be Filled By O.E.M."), Some("To Be Filled By O.E.M."), None),
            (Some("To Be Filled By O.E.M.".into()), None),
            "Platzhalter bleibt (wird später als „nicht hinterlegt“ erkannt)"
        );
        assert_eq!(model_name(None, None, None), (None, None));
    }

    #[test]
    fn lizenzart() {
        assert_eq!(license_kind("OEM:DM"), "OEM");
        assert_eq!(license_kind("OEM:NONSLP"), "OEM");
        assert_eq!(license_kind("Retail"), "Retail");
        assert_eq!(license_kind("Volume:MAK"), "Volumen");
        assert_eq!(license_kind("Volume:GVLK"), "Volumen");
        assert_eq!(license_kind("Irgendwas"), "Irgendwas");
    }

    #[test]
    fn entra_id_und_domaene() {
        let joined = |t: &str| AadJoin::Joined { tenant: Some(t.into()) };
        assert_eq!(combine_join("workgroup", Some("WORKGROUP"), &AadJoin::None), ("workgroup".into(), Some("WORKGROUP".into())));
        assert_eq!(combine_join("domain", Some("firma.local"), &AadJoin::Unknown), ("domain".into(), Some("firma.local".into())), "Funktion fehlt");
        assert_eq!(combine_join("workgroup", Some("WORKGROUP"), &joined("Contoso AG")), ("entra".into(), Some("Contoso AG".into())), "nur Entra ID");
        assert_eq!(combine_join("none", None, &joined("Contoso AG")), ("entra".into(), Some("Contoso AG".into())));
        assert_eq!(
            combine_join("domain", Some("firma.local"), &joined("Contoso AG")),
            ("hybrid".into(), Some("firma.local · Contoso AG".into())),
            "Hybrid: beides anzeigen"
        );
        assert_eq!(combine_join("domain", Some("firma.local"), &AadJoin::Joined { tenant: None }), ("hybrid".into(), Some("firma.local".into())));
        assert_eq!(combine_join("workgroup", Some("WORKGROUP"), &AadJoin::Joined { tenant: Some("  ".into()) }), ("entra".into(), None));
    }

    #[test]
    fn tastaturlayout_aus_hkl() {
        assert_eq!(klid_from_hkl(0x0807_0807), KlidRef::Klid("00000807".into()), "Deutsch (Schweiz)");
        assert_eq!(klid_from_hkl(0x0000_0407), KlidRef::Klid("00000407".into()));
        assert_eq!(klid_from_hkl(0x0409_0807), KlidRef::Klid("00000409".into()), "Sprache de-CH mit US-Layout");
        assert_eq!(klid_from_hkl(0xF002_0409), KlidRef::LayoutId(2), "Varianten-Layout");
        assert_eq!(klid_from_hkl(0xFFFF_FFFF_F001_0409), KlidRef::LayoutId(1), "64-Bit-Handle mit gesetzten oberen Bits");
    }

    #[test]
    fn teilschluessel_nur_5_zeichen() {
        assert_eq!(check_partial_key("3V66T").as_deref(), Some("3V66T"));
        assert_eq!(check_partial_key(" t83gx ").as_deref(), Some("T83GX"));
        assert_eq!(check_partial_key("VK7JG-NPHTM-C97JM-9MPGT-3V66T"), None, "nie den ganzen Schlüssel");
        assert_eq!(check_partial_key("3V66"), None);
        assert_eq!(check_partial_key("3V-6T"), None);
    }
}
