//! Modul Infos → Reiter „Akku“. Nur lesen.
//!
//! * Akkus finden: SetupAPI, Geräteschnittstelle GUID_DEVICE_BATTERY (nur vorhandene)
//! * Je Akku: `IOCTL_BATTERY_QUERY_TAG`, dann `IOCTL_BATTERY_QUERY_INFORMATION`
//!   (Design-/Voll-Ladekapazität in mWh, Zyklen, Chemie, Name, Hersteller) und
//!   `IOCTL_BATTERY_QUERY_STATUS` (aktuelle Ladung). Geht ohne Adminrechte.
//! * Netzteil, Ladestand gesamt, Restlaufzeit: `GetSystemPowerStatus`
//!
//! Grenzfälle (Akku wird getauscht, meldet nichts, Werte 0 oder unsinnig) ergeben nie
//! eine Division durch 0: `health()` liefert dann einen Grund statt einer Zahl.

use crate::val::{self, Val};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    /// Voll-Ladekapazität ÷ Designkapazität in Prozent, höchstens 100
    pub percent: f64,
    /// Voll-Ladekapazität lag über der Designkapazität (neuer Akku, Kalibrierung) → auf 100 % begrenzt
    pub capped: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub name: Val<String>,
    pub manufacturer: Val<String>,
    pub chemistry: Val<String>,
    /// mWh
    pub design_mwh: Val<u32>,
    /// mWh
    pub full_mwh: Val<u32>,
    pub cycles: Val<u32>,
    pub health: Val<Health>,
    /// aktuelle Ladung dieses Akkus in Prozent
    pub charge_pct: Val<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryInfo {
    pub batteries: Val<Vec<Battery>>,
    /// Netzteil angeschlossen
    pub ac_online: Option<bool>,
    pub charging: Option<bool>,
    /// Ladestand gesamt (Windows)
    pub charge_pct: Option<u32>,
    /// geschätzte Restlaufzeit in Sekunden (nur im Akkubetrieb)
    pub remaining_sec: Option<u32>,
}

/// Unbekannte Kapazität laut battery.h
const UNKNOWN: u32 = 0xFFFF_FFFF;

/// Akkuzustand. Err = Grund, warum es keine Zahl gibt.
pub fn health(design: u32, full: u32) -> Result<Health, &'static str> {
    if design == 0 || design == UNKNOWN {
        return Err("Der Akku meldet keine Designkapazität.");
    }
    if full == 0 || full == UNKNOWN {
        return Err("Der Akku meldet keine Voll-Ladekapazität.");
    }
    let raw = f64::from(full) / f64::from(design) * 100.0;
    // Über 150 % ist ein Messfehler, kein Akku
    if raw > 150.0 {
        return Err("Die gemeldeten Kapazitäten passen nicht zusammen.");
    }
    Ok(Health { percent: (raw.min(100.0) * 10.0).round() / 10.0, capped: raw > 100.0 })
}

/// Chemie (4 Zeichen, z. B. "LION", "LiP ") → Anzeige.
pub fn chemistry_label(raw: &[u8; 4]) -> Option<String> {
    let s: String = raw.iter().filter(|b| b.is_ascii_graphic()).map(|&b| b as char).collect();
    let u = s.to_uppercase().replace('-', "");
    if u.is_empty() {
        return None;
    }
    Some(
        match u.as_str() {
            "LION" | "LII" | "LI" => "Lithium-Ionen",
            "LIP" | "LIPO" | "LIPOL" => "Lithium-Polymer",
            "NIMH" => "Nickel-Metallhydrid",
            "NICD" => "Nickel-Cadmium",
            "PBAC" => "Blei-Säure",
            "RAM" => "Alkali-Mangan (wiederaufladbar)",
            _ => return Some(s),
        }
        .into(),
    )
}

/// Werte eines Akkus aufbereiten (reine Logik, getestet).
#[allow(clippy::too_many_arguments)]
pub fn build(
    capabilities: u32,
    chemistry: &[u8; 4],
    design: u32,
    full: u32,
    cycles: u32,
    current: Option<u32>,
    name: Option<String>,
    manufacturer: Option<String>,
) -> Battery {
    const RELATIVE: u32 = 0x4000_0000; // BATTERY_CAPACITY_RELATIVE: nur Prozentwerte, keine mWh
    let relative = capabilities & RELATIVE != 0;
    let known = |v: u32| v != 0 && v != UNKNOWN;
    let mwh = |v: u32| {
        if relative {
            Val::na("Der Akku meldet nur relative Werte (keine Wh).")
        } else if known(v) {
            Val::ok(v)
        } else {
            Val::na("Der Akku meldet diesen Wert nicht.")
        }
    };
    let charge_pct = match current {
        Some(c) if known(full) && c != UNKNOWN => Val::ok(((u64::from(c) * 100 / u64::from(full)).min(100)) as u32),
        _ => Val::na("Der Akku meldet keinen Ladestand."),
    };
    Battery {
        name: val::text(name.as_deref(), "Der Akku meldet keinen Namen."),
        manufacturer: val::text(manufacturer.as_deref(), "Der Akku meldet keinen Hersteller."),
        chemistry: chemistry_label(chemistry).map(Val::ok).unwrap_or_else(|| Val::na("Nicht gemeldet.")),
        design_mwh: mwh(design),
        full_mwh: mwh(full),
        // 0 heisst bei vielen Geräten „wird nicht gezählt“
        cycles: if cycles > 0 { Val::ok(cycles) } else { Val::na("nicht gemeldet") },
        health: if relative { Val::na("Der Akku meldet nur relative Werte.") } else { health(design, full).map_err(String::from).into() },
        charge_pct,
    }
}

#[tauri::command]
pub async fn info_battery() -> Result<BatteryInfo, String> {
    crate::blocking(|| Ok(imp::read())).await
}

/// Schnell (ein Aufruf): Hat das Gerät überhaupt einen Akku? Entscheidet über den Reiter.
#[tauri::command]
pub fn info_battery_present() -> bool {
    imp::present()
}

#[cfg(windows)]
pub(crate) mod imp {
    use super::{build, Battery, BatteryInfo};
    use crate::val::Val;
    use crate::winutil::{from_wide, OwnedHandle};
    use std::ffi::c_void;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    };
    use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::Power::{
        BatteryDeviceName, BatteryInformation, BatteryManufactureName, GetSystemPowerStatus, BATTERY_INFORMATION,
        BATTERY_QUERY_INFORMATION, BATTERY_STATUS, BATTERY_WAIT_STATUS, GUID_DEVICE_BATTERY, IOCTL_BATTERY_QUERY_INFORMATION,
        IOCTL_BATTERY_QUERY_STATUS, IOCTL_BATTERY_QUERY_TAG, SYSTEM_POWER_STATUS,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    fn power_status() -> Option<SYSTEM_POWER_STATUS> {
        // SAFETY: reines C-Struct; wird beschrieben.
        let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        (unsafe { GetSystemPowerStatus(&mut s) } != 0).then_some(s)
    }

    pub fn present() -> bool {
        // BatteryFlag 128 = kein Akku, 255 = unbekannt
        match power_status() {
            Some(s) if s.BatteryFlag != 255 => s.BatteryFlag & 128 == 0,
            _ => count() > 0,
        }
    }

    fn count() -> usize {
        device_paths().len()
    }

    /// Gerätepfade aller vorhandenen Akkus.
    fn device_paths() -> Vec<Vec<u16>> {
        struct Set(HDEVINFO);
        impl Drop for Set {
            fn drop(&mut self) {
                // SAFETY: Liste stammt von SetupDiGetClassDevsW.
                unsafe { SetupDiDestroyDeviceInfoList(self.0) };
            }
        }
        // SAFETY: Liste wird über Set freigegeben.
        let h = unsafe { SetupDiGetClassDevsW(&GUID_DEVICE_BATTERY, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) };
        if h == 0 || h == -1 {
            return Vec::new();
        }
        let set = Set(h);
        let mut out = Vec::new();
        for i in 0..8u32 {
            // SAFETY: cbSize gesetzt, Rest genullt.
            let mut did: SP_DEVICE_INTERFACE_DATA = unsafe { std::mem::zeroed() };
            did.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            // SAFETY: did korrekt initialisiert.
            if unsafe { SetupDiEnumDeviceInterfaces(set.0, std::ptr::null(), &GUID_DEVICE_BATTERY, i, &mut did) } == 0 {
                break;
            }
            let mut needed = 0u32;
            // SAFETY: fragt nur die Grösse ab.
            unsafe { SetupDiGetDeviceInterfaceDetailW(set.0, &did, std::ptr::null_mut(), 0, &mut needed, std::ptr::null_mut()) };
            if !(8..=4096).contains(&needed) {
                continue;
            }
            let mut buf = vec![0u64; (needed as usize).div_ceil(8)]; // ausgerichtet
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            // SAFETY: cbSize = Grösse der festen Struktur (so verlangt es die API), Puffer ist gross genug.
            unsafe { (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32 };
            // SAFETY: Puffer hat `needed` Bytes.
            if unsafe { SetupDiGetDeviceInterfaceDetailW(set.0, &did, detail, needed, std::ptr::null_mut(), std::ptr::null_mut()) } == 0 {
                continue;
            }
            // DevicePath beginnt direkt nach cbSize (4 Byte) und ist nullterminiert
            // SAFETY: innerhalb des Puffers, nullterminiert laut API.
            let path_ptr = unsafe { std::ptr::addr_of!((*detail).DevicePath) } as *const u16;
            let max = (needed as usize - 4) / 2;
            // SAFETY: höchstens `max` Zeichen innerhalb des Puffers lesen.
            let slice = unsafe { std::slice::from_raw_parts(path_ptr, max) };
            let end = slice.iter().position(|&c| c == 0).unwrap_or(max);
            let mut path = slice[..end].to_vec();
            path.push(0);
            out.push(path);
        }
        out
    }

    fn ioctl<I, O>(h: &OwnedHandle, code: u32, input: &I, output: &mut O, out_size: usize) -> Option<u32> {
        let mut got = 0u32;
        // SAFETY: Ein- und Ausgabe sind gültige Puffer der angegebenen Grössen.
        let ok = unsafe {
            DeviceIoControl(
                h.0,
                code,
                input as *const I as *const c_void,
                std::mem::size_of::<I>() as u32,
                output as *mut O as *mut c_void,
                out_size as u32,
                &mut got,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(got)
    }

    fn query_string(h: &OwnedHandle, tag: u32, level: i32) -> Option<String> {
        let q = BATTERY_QUERY_INFORMATION { BatteryTag: tag, InformationLevel: level, AtRate: 0 };
        let mut buf = [0u16; 128];
        let size = std::mem::size_of_val(&buf);
        let got = ioctl(h, IOCTL_BATTERY_QUERY_INFORMATION, &q, &mut buf, size)?;
        Some(from_wide(&buf[..(got as usize / 2).min(buf.len())])).filter(|s| !s.trim().is_empty())
    }

    fn read_one(path: &[u16]) -> Option<Battery> {
        // SAFETY: path ist nullterminiert; Handle wird über OwnedHandle geschlossen.
        let h = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        let h = OwnedHandle::new(h)?;
        let wait = 0u32; // nicht warten
        let mut tag = 0u32;
        ioctl(&h, IOCTL_BATTERY_QUERY_TAG, &wait, &mut tag, 4)?;
        if tag == 0 {
            return None; // Schacht leer (Akku wird gerade getauscht)
        }
        let q = BATTERY_QUERY_INFORMATION { BatteryTag: tag, InformationLevel: BatteryInformation, AtRate: 0 };
        // SAFETY: reines C-Struct, nullen ist gültig.
        let mut info: BATTERY_INFORMATION = unsafe { std::mem::zeroed() };
        ioctl(&h, IOCTL_BATTERY_QUERY_INFORMATION, &q, &mut info, std::mem::size_of::<BATTERY_INFORMATION>())?;
        let ws = BATTERY_WAIT_STATUS { BatteryTag: tag, Timeout: 0, PowerState: 0, LowCapacity: 0, HighCapacity: 0 };
        // SAFETY: reines C-Struct.
        let mut st: BATTERY_STATUS = unsafe { std::mem::zeroed() };
        let current = ioctl(&h, IOCTL_BATTERY_QUERY_STATUS, &ws, &mut st, std::mem::size_of::<BATTERY_STATUS>()).map(|_| st.Capacity);
        Some(build(
            info.Capabilities,
            &info.Chemistry,
            info.DesignedCapacity,
            info.FullChargedCapacity,
            info.CycleCount,
            current,
            query_string(&h, tag, BatteryDeviceName),
            query_string(&h, tag, BatteryManufactureName),
        ))
    }

    pub fn read() -> BatteryInfo {
        let s = power_status();
        let batteries: Vec<Battery> = device_paths().iter().filter_map(|p| read_one(p)).collect();
        BatteryInfo {
            batteries: if batteries.is_empty() { Val::na("Kein Akku gefunden (oder er meldet keine Daten).") } else { Val::ok(batteries) },
            ac_online: s.and_then(|s| match s.ACLineStatus {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            }),
            charging: s.filter(|s| s.BatteryFlag != 255).map(|s| s.BatteryFlag & 8 != 0),
            charge_pct: s.and_then(|s| (s.BatteryLifePercent <= 100).then_some(u32::from(s.BatteryLifePercent))),
            remaining_sec: s.and_then(|s| (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime)),
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod imp {
    use super::BatteryInfo;
    use crate::val::Val;
    pub fn present() -> bool {
        false
    }
    pub fn read() -> BatteryInfo {
        BatteryInfo { batteries: Val::na("Nur unter Windows verfügbar."), ac_online: None, charging: None, charge_pct: None, remaining_sec: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn akkuzustand() {
        assert_eq!(health(56_500, 49_200), Ok(Health { percent: 87.1, capped: false }));
        assert_eq!(health(50_000, 25_000).unwrap().percent, 50.0);
        assert_eq!(health(50_000, 50_000), Ok(Health { percent: 100.0, capped: false }));
    }

    #[test]
    fn akkuzustand_grenzfaelle() {
        assert!(health(0, 40_000).is_err(), "Designkapazität 0 → keine Division");
        assert!(health(UNKNOWN, 40_000).is_err(), "Designkapazität unbekannt");
        assert!(health(50_000, 0).is_err(), "Akku meldet nichts");
        assert!(health(50_000, UNKNOWN).is_err());
        assert_eq!(health(50_000, 52_000), Ok(Health { percent: 100.0, capped: true }), "über Design → 100 %, markiert");
        assert!(health(10, 50_000).is_err(), "Unsinn (5000 %) wird abgelehnt");
    }

    #[test]
    fn chemie() {
        assert_eq!(chemistry_label(b"LION").as_deref(), Some("Lithium-Ionen"));
        assert_eq!(chemistry_label(b"Li-I").as_deref(), Some("Lithium-Ionen"));
        assert_eq!(chemistry_label(b"LiP ").as_deref(), Some("Lithium-Polymer"));
        assert_eq!(chemistry_label(b"PBAC").as_deref(), Some("Blei-Säure"));
        assert_eq!(chemistry_label(b"XYZ1").as_deref(), Some("XYZ1"));
        assert_eq!(chemistry_label(&[0, 0, 0, 0]), None);
    }

    #[test]
    fn akku_aufbereiten() {
        let b = build(0x8000_0000, b"LION", 56_500, 49_200, 214, Some(24_600), Some("5B10W51867".into()), Some("SMP".into()));
        assert_eq!(b.design_mwh, Val::ok(56_500));
        assert_eq!(b.full_mwh, Val::ok(49_200));
        assert_eq!(b.cycles, Val::ok(214));
        assert_eq!(b.charge_pct, Val::ok(50));
        assert_eq!(b.health.value().map(|h| h.percent), Some(87.1));
        // Zyklen 0 = nicht gemeldet; Ladung ohne Voll-Ladekapazität → kein Wert
        let b = build(0, b"LiP ", 40_000, 0, 0, Some(10_000), None, Some("To Be Filled By O.E.M.".into()));
        assert!(matches!(b.cycles, Val::Na { .. }));
        assert!(matches!(b.charge_pct, Val::Na { .. }));
        assert!(matches!(b.health, Val::Na { .. }));
        assert!(matches!(b.manufacturer, Val::Empty { .. }), "Platzhalter erkannt");
        // Nur relative Werte (Prozent statt mWh)
        let b = build(0x4000_0000, b"LION", 100, 100, 0, Some(80), None, None);
        assert!(matches!(b.design_mwh, Val::Na { .. }));
        assert!(matches!(b.health, Val::Na { .. }));
        assert_eq!(b.charge_pct, Val::ok(80));
    }
}
