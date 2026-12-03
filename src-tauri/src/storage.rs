//! Modul Infos → Reiter „Laufwerke“: physische Laufwerke und Volumes. Nur lesen.
//!
//! * Physische Laufwerke: `\\.\PhysicalDriveN` OHNE Zugriffsrechte öffnen (geht ohne
//!   Admin), dann `IOCTL_STORAGE_QUERY_PROPERTY` (Modell, Seriennummer, Bus, „Seek Penalty“
//!   = Festplatte) und `IOCTL_DISK_GET_DRIVE_GEOMETRY_EX` (Grösse).
//! * Gesundheit nach Windows (Gesund/Warnung/Fehlerhaft): nur über die Storage-Management-API
//!   → PowerShell `Get-PhysicalDisk` (eigener Befehl, damit der Reiter nicht darauf wartet).
//!   Keine SMART-Rohwerte (kommen in Etappe 2).
//! * Volumes: `GetLogicalDrives`, `GetDriveTypeW`, `GetVolumeInformationW`, `GetDiskFreeSpaceExW`.
//!   **Netzlaufwerke werden nie abgefragt** (ein getrenntes Netzlaufwerk kann minutenlang
//!   blockieren) – nur Buchstabe und gespeicherter Pfad aus HKCU\Network.

use crate::val::{self, Val};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalDisk {
    /// N aus \\.\PhysicalDriveN (= DeviceId bei Get-PhysicalDisk)
    pub index: u32,
    pub model: Val<String>,
    pub serial: Val<String>,
    pub size: Val<u64>,
    /// "nvme-ssd" | "sata-ssd" | "ssd" | "hdd" | "usb" | "sd" | "virtual" | "unknown"
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    /// "C:"
    pub letter: String,
    pub label: Val<String>,
    pub fs: Val<String>,
    pub size: Val<u64>,
    pub free: Val<u64>,
    /// Windows-Laufwerk (%SystemDrive%)
    pub system: bool,
    /// "fixed" | "removable" | "network" | "cdrom" | "ram"
    pub kind: String,
    /// Netzlaufwerk: gespeicherter Pfad (\\server\freigabe), ohne Netzzugriff gelesen
    pub remote_path: Option<String>,
    /// Nummer des physischen Laufwerks (für die Gesundheit des Systemlaufwerks in der Übersicht)
    pub disk_index: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub disks: Val<Vec<PhysicalDisk>>,
    pub volumes: Val<Vec<Volume>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiskHealth {
    pub index: u32,
    /// "healthy" | "warning" | "unhealthy" | "unknown"
    pub health: String,
}

// Bus-Typen (STORAGE_BUS_TYPE, ntddstor.h)
const BUS_ATA: u32 = 3;
const BUS_USB: u32 = 7;
const BUS_SATA: u32 = 11;
const BUS_SD: u32 = 12;
const BUS_MMC: u32 = 13;
const BUS_VIRTUAL: u32 = 14;
const BUS_FILE_VIRTUAL: u32 = 15;
const BUS_NVME: u32 = 17;
const BUS_UFS: u32 = 19;

/// Laufwerkstyp aus Bus und „Seek Penalty“ (true = drehende Platte).
pub fn disk_kind(bus: u32, seek_penalty: Option<bool>) -> &'static str {
    match (bus, seek_penalty) {
        (BUS_USB, _) => "usb",
        (BUS_SD | BUS_MMC, _) => "sd",
        (BUS_VIRTUAL | BUS_FILE_VIRTUAL, _) => "virtual",
        (BUS_NVME, _) => "nvme-ssd",
        (_, Some(true)) => "hdd",
        (BUS_SATA | BUS_ATA, Some(false)) => "sata-ssd",
        (BUS_UFS, _) | (_, Some(false)) => "ssd",
        _ => "unknown",
    }
}

/// Felder aus STORAGE_DEVICE_DESCRIPTOR (Byte-Offsets laut ntddstor.h):
/// VendorIdOffset @12, ProductIdOffset @16, SerialNumberOffset @24, BusType @28.
/// Die Zeichenketten sind nullterminiertes ASCII; Offset 0 = keine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceDescriptor {
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
    pub bus: u32,
}

pub fn parse_device_descriptor(buf: &[u8]) -> DeviceDescriptor {
    let u32_at = |o: usize| buf.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0);
    let string_at = |off: u32| -> Option<String> {
        let off = off as usize;
        if off == 0 || off >= buf.len() {
            return None;
        }
        let end = buf[off..].iter().position(|&b| b == 0).map(|p| off + p).unwrap_or(buf.len());
        let s = val::clean(&String::from_utf8_lossy(&buf[off..end]));
        (!s.is_empty()).then_some(s)
    };
    DeviceDescriptor { vendor: string_at(u32_at(12)), product: string_at(u32_at(16)), serial: string_at(u32_at(24)), bus: u32_at(28) }
}

/// Modellname: Hersteller + Produkt, ohne Füllwörter wie "ATA" oder "NVMe" als Hersteller.
pub fn model_label(vendor: Option<&str>, product: Option<&str>) -> Option<String> {
    let v = vendor.map(str::trim).filter(|v| !v.is_empty() && !matches!(v.to_uppercase().as_str(), "ATA" | "NVME" | "SCSI" | "USB"));
    let p = product.map(str::trim).filter(|p| !p.is_empty());
    match (v, p) {
        (Some(v), Some(p)) if p.to_lowercase().starts_with(&v.to_lowercase()) => Some(p.to_string()),
        (Some(v), Some(p)) => Some(format!("{v} {p}")),
        (None, Some(p)) => Some(p.to_string()),
        (Some(v), None) => Some(v.to_string()),
        (None, None) => None,
    }
}

/// Seriennummer aufräumen: NVMe-Seriennummern enden oft mit "." oder haben Leerzeichen.
pub fn clean_serial(raw: &str) -> String {
    val::clean(raw).trim_end_matches('.').trim().to_string()
}

/// Erstes physisches Laufwerk aus VOLUME_DISK_EXTENTS (NumberOfDiskExtents @0, erstes DiskNumber @8).
pub fn first_disk_of_extents(buf: &[u8]) -> Option<u32> {
    let n = u32::from_le_bytes(buf.get(0..4)?.try_into().ok()?);
    if n == 0 {
        return None;
    }
    Some(u32::from_le_bytes(buf.get(8..12)?.try_into().ok()?))
}

/// Ausgabe des Health-Skripts: Zeilen "DeviceId|HealthStatus".
pub fn parse_health(text: &str) -> Vec<DiskHealth> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.trim().split('|');
            let index: u32 = parts.next()?.trim().parse().ok()?;
            let health = match parts.next()?.trim().to_lowercase().as_str() {
                "healthy" | "0" => "healthy",
                "warning" | "1" => "warning",
                "unhealthy" | "2" => "unhealthy",
                _ => "unknown",
            };
            Some(DiskHealth { index, health: health.into() })
        })
        .collect()
}

/// Festes Skript (keine Benutzereingaben): Laufwerksnummer und Gesundheit nach Windows.
const HEALTH_SCRIPT: &str =
    "Get-PhysicalDisk | ForEach-Object { '{0}|{1}' -f $_.DeviceId, $_.HealthStatus }";

/// Physische Laufwerke (auch für die Temps-Seite und die SMART-Details).
pub fn physical_disks() -> Result<Vec<PhysicalDisk>, String> {
    imp::disks()
}

#[tauri::command]
pub async fn info_storage() -> Result<StorageInfo, String> {
    crate::blocking(|| Ok(StorageInfo { disks: imp::disks().into(), volumes: imp::volumes().into() })).await
}

/// Langsam (PowerShell, 1–5 s) – darum ein eigener Befehl; die Ansicht füllt den Status nach.
#[tauri::command]
pub async fn info_disk_health() -> Result<Vec<DiskHealth>, String> {
    crate::blocking(|| crate::ps::run_fixed(HEALTH_SCRIPT, std::time::Duration::from_secs(20)).map(|t| parse_health(&t))).await
}

#[cfg(windows)]
pub(crate) mod imp {
    use super::{clean_serial, disk_kind, first_disk_of_extents, model_label, parse_device_descriptor, PhysicalDisk, Volume};
    use crate::val::{self, Val};
    use crate::winreg::{read_string, Root};
    use crate::winutil::{from_wide, wide, NoErrorDialogs, OwnedHandle};
    use std::ffi::c_void;
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{
        IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty, STORAGE_PROPERTY_QUERY,
    };

    /// IOCTL mit Ausgabepuffer; gibt die gelesenen Bytes zurück.
    fn ioctl(h: &OwnedHandle, code: u32, input: &[u8], out_len: usize) -> Option<Vec<u8>> {
        let mut out = vec![0u8; out_len];
        let mut got = 0u32;
        // SAFETY: Puffer haben die angegebenen Längen; synchroner Aufruf ohne OVERLAPPED.
        let ok = unsafe {
            DeviceIoControl(
                h.0,
                code,
                if input.is_empty() { std::ptr::null() } else { input.as_ptr() as *const c_void },
                input.len() as u32,
                out.as_mut_ptr() as *mut c_void,
                out.len() as u32,
                &mut got,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then(|| {
            out.truncate((got as usize).min(out_len));
            out
        })
    }

    fn property_query(id: i32) -> Vec<u8> {
        let q = STORAGE_PROPERTY_QUERY { PropertyId: id, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
        // SAFETY: reines C-Struct als Bytes ansehen (nur lesen, während q lebt).
        unsafe { std::slice::from_raw_parts(&q as *const _ as *const u8, std::mem::size_of::<STORAGE_PROPERTY_QUERY>()) }.to_vec()
    }

    pub fn disks() -> Result<Vec<PhysicalDisk>, String> {
        let _guard = NoErrorDialogs::new();
        let mut out = Vec::new();
        for index in 0..32u32 {
            let path = wide(&format!(r"\\.\PhysicalDrive{index}"));
            // Zugriff 0 = nur Geräteabfragen, dafür braucht es keine Adminrechte
            // SAFETY: path ist nullterminiert; der Handle wird über OwnedHandle geschlossen.
            let h = unsafe {
                CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
            };
            let Some(h) = OwnedHandle::new(h) else { continue };
            let desc = ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &property_query(StorageDeviceProperty), 1024)
                .map(|b| parse_device_descriptor(&b))
                .unwrap_or_default();
            // DEVICE_SEEK_PENALTY_DESCRIPTOR: IncursSeekPenalty (BOOLEAN) @8
            let seek = ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &property_query(StorageDeviceSeekPenaltyProperty), 12)
                .and_then(|b| b.get(8).map(|&v| v != 0));
            // DISK_GEOMETRY_EX: DiskSize (i64) @24
            let size = ioctl(&h, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], 256)
                .and_then(|b| b.get(24..32).map(|s| i64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])))
                .filter(|&s| s > 0)
                .map(|s| Val::ok(s as u64))
                .unwrap_or_else(|| Val::na("Grösse nicht lesbar (kein Datenträger eingelegt?)."));
            const MISSING: &str = "Das Laufwerk meldet diesen Wert nicht.";
            out.push(PhysicalDisk {
                index,
                model: val::text(model_label(desc.vendor.as_deref(), desc.product.as_deref()).as_deref(), MISSING),
                serial: val::text(desc.serial.as_deref().map(clean_serial).as_deref(), MISSING),
                size,
                kind: disk_kind(desc.bus, seek).into(),
            });
        }
        Ok(out)
    }

    /// Auf welchem physischen Laufwerk liegt das Volume? (\\.\C: ohne Zugriffsrechte öffnen)
    fn disk_of_volume(letter: &str) -> Option<u32> {
        let path = wide(&format!(r"\\.\{letter}"));
        // SAFETY: path ist nullterminiert; Handle wird über OwnedHandle geschlossen.
        let h = unsafe {
            CreateFileW(path.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
        };
        let h = OwnedHandle::new(h)?;
        first_disk_of_extents(&ioctl(&h, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], 256)?)
    }

    // Laufwerkstypen von GetDriveTypeW (winbase.h)
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_REMOTE: u32 = 4;
    const DRIVE_CDROM: u32 = 5;
    const DRIVE_RAMDISK: u32 = 6;

    pub fn volumes() -> Result<Vec<Volume>, String> {
        use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
        let _guard = NoErrorDialogs::new();
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
        // SAFETY: einfacher Aufruf.
        let mask = unsafe { GetLogicalDrives() };
        let mut out = Vec::new();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let letter = format!("{}:", (b'A' + i as u8) as char);
            let root = wide(&format!("{letter}\\"));
            // SAFETY: root ist nullterminiert. Fragt nur den Typ ab (kein Zugriff aufs Netz).
            let kind = match unsafe { GetDriveTypeW(root.as_ptr()) } {
                DRIVE_FIXED => "fixed",
                DRIVE_REMOVABLE => "removable",
                DRIVE_REMOTE => "network",
                DRIVE_CDROM => "cdrom",
                DRIVE_RAMDISK => "ram",
                _ => continue,
            };
            if kind == "network" || kind == "cdrom" {
                // NIE abfragen: Netzlaufwerk kann minutenlang blockieren, CD-Laufwerk anlaufen
                let remote_path = (kind == "network")
                    .then(|| read_string(Root::CurrentUser, &format!(r"Network\{}", &letter[..1]), "RemotePath").ok().flatten())
                    .flatten();
                let why = if kind == "network" { "Netzlaufwerke werden nicht abgefragt." } else { "Optische Laufwerke werden nicht abgefragt." };
                out.push(Volume {
                    system: false,
                    label: Val::na(why),
                    fs: Val::na(why),
                    size: Val::na(why),
                    free: Val::na(why),
                    kind: kind.into(),
                    remote_path,
                    disk_index: None,
                    letter,
                });
                continue;
            }
            let mut name = [0u16; 261];
            let mut fs = [0u16; 261];
            // SAFETY: Puffer haben die angegebenen Längen; übrige Zeiger dürfen null sein.
            let info_ok = unsafe {
                GetVolumeInformationW(
                    root.as_ptr(),
                    name.as_mut_ptr(),
                    name.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    fs.as_mut_ptr(),
                    fs.len() as u32,
                )
            } != 0;
            let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
            // SAFETY: Ausgabewerte werden beschrieben.
            let space_ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) } != 0;
            let not_ready = "Kein Datenträger oder nicht bereit.";
            let label = from_wide(&name);
            out.push(Volume {
                system: letter == system,
                label: if !info_ok {
                    Val::na(not_ready)
                } else if label.is_empty() {
                    Val::Empty { raw: String::new() }
                } else {
                    Val::ok(label)
                },
                fs: if info_ok { Val::ok(from_wide(&fs)) } else { Val::na(not_ready) },
                size: if space_ok { Val::ok(total) } else { Val::na(not_ready) },
                free: if space_ok { Val::ok(free) } else { Val::na(not_ready) },
                kind: kind.into(),
                remote_path: None,
                disk_index: disk_of_volume(&letter),
                letter,
            });
        }
        Ok(out)
    }
}

#[cfg(not(windows))]
pub(crate) mod imp {
    use super::{PhysicalDisk, Volume};
    pub fn disks() -> Result<Vec<PhysicalDisk>, String> {
        Err("Nur unter Windows verfügbar.".into())
    }
    pub fn volumes() -> Result<Vec<Volume>, String> {
        Err("Nur unter Windows verfügbar.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laufwerkstyp() {
        assert_eq!(disk_kind(BUS_NVME, Some(false)), "nvme-ssd");
        assert_eq!(disk_kind(BUS_NVME, None), "nvme-ssd");
        assert_eq!(disk_kind(BUS_SATA, Some(false)), "sata-ssd");
        assert_eq!(disk_kind(BUS_SATA, Some(true)), "hdd");
        assert_eq!(disk_kind(BUS_ATA, Some(true)), "hdd");
        assert_eq!(disk_kind(BUS_USB, Some(true)), "usb", "USB zählt als USB, egal was drin ist");
        assert_eq!(disk_kind(BUS_MMC, Some(false)), "sd", "eMMC in Billig-Laptops");
        assert_eq!(disk_kind(BUS_FILE_VIRTUAL, Some(false)), "virtual", "eingebundene VHD");
        assert_eq!(disk_kind(8, Some(false)), "ssd", "RAID-Controller ohne Seek Penalty");
        assert_eq!(disk_kind(BUS_SATA, None), "unknown");
    }

    fn descriptor(vendor: &str, product: &str, serial: &str, bus: u32) -> Vec<u8> {
        let mut b = vec![0u8; 40];
        b[28..32].copy_from_slice(&bus.to_le_bytes());
        let mut put = |field: usize, s: &str| {
            if s.is_empty() {
                return;
            }
            let off = b.len() as u32;
            b.extend_from_slice(s.as_bytes());
            b.push(0);
            b[field..field + 4].copy_from_slice(&off.to_le_bytes());
        };
        put(12, vendor);
        put(16, product);
        put(24, serial);
        b
    }

    #[test]
    fn geraetebeschreibung() {
        let d = parse_device_descriptor(&descriptor("", "Samsung SSD 980 PRO 1TB", "S5GXNF0R123456K", BUS_NVME));
        assert_eq!(d.vendor, None);
        assert_eq!(d.product.as_deref(), Some("Samsung SSD 980 PRO 1TB"));
        assert_eq!(d.serial.as_deref(), Some("S5GXNF0R123456K"));
        assert_eq!(d.bus, BUS_NVME);
        // Offsets ausserhalb des Puffers → einfach keine Werte
        let mut bad = descriptor("X", "Y", "Z", 3);
        bad[16..20].copy_from_slice(&9999u32.to_le_bytes());
        assert_eq!(parse_device_descriptor(&bad).product, None);
        assert_eq!(parse_device_descriptor(&[1, 2, 3]), DeviceDescriptor::default());
        for cut in 0..60 {
            let _ = parse_device_descriptor(&descriptor("WDC", "WD10EZEX", "WD-123", 11)[..cut.min(60)]);
        }
    }

    #[test]
    fn modell_und_serie() {
        assert_eq!(model_label(Some("ATA"), Some("CT500MX500SSD1")).as_deref(), Some("CT500MX500SSD1"));
        assert_eq!(model_label(Some("NVMe"), Some("Samsung SSD 980")).as_deref(), Some("Samsung SSD 980"));
        assert_eq!(model_label(Some("Kingston"), Some("DataTraveler 3.0")).as_deref(), Some("Kingston DataTraveler 3.0"));
        assert_eq!(model_label(Some("WDC"), Some("WDC WD10EZEX-08WN4A0")).as_deref(), Some("WDC WD10EZEX-08WN4A0"));
        assert_eq!(model_label(None, None), None);
        assert_eq!(clean_serial("0025_3881_1234_5678."), "0025_3881_1234_5678");
        assert_eq!(clean_serial("  WD-WCC4E1234567  "), "WD-WCC4E1234567");
    }

    #[test]
    fn volume_auf_laufwerk() {
        let mut b = vec![0u8; 32];
        b[0..4].copy_from_slice(&1u32.to_le_bytes());
        b[8..12].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(first_disk_of_extents(&b), Some(2));
        assert_eq!(first_disk_of_extents(&[0u8; 32]), None, "keine Extents");
        assert_eq!(first_disk_of_extents(&b[..10]), None, "abgeschnitten");
    }

    #[test]
    fn gesundheit_auswerten() {
        let out = "0|Healthy\r\n1|Warning\n2|Unhealthy\n3|Unknown\nMüll\n|Healthy\n4|0\n";
        let h = parse_health(out);
        assert_eq!(h.len(), 5);
        assert_eq!(h[0], DiskHealth { index: 0, health: "healthy".into() });
        assert_eq!(h[1].health, "warning");
        assert_eq!(h[2].health, "unhealthy");
        assert_eq!(h[3].health, "unknown");
        assert_eq!(h[4], DiskHealth { index: 4, health: "healthy".into() }, "Zahlenwert statt Text");
        assert!(parse_health("").is_empty());
    }
}
