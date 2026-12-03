//! Laufwerks-Temperatur und SMART-Details (Etappe 2) – nur lesen.
//!
//! Datenquellen, in dieser Reihenfolge:
//! 1. **Temperatur:** `IOCTL_STORAGE_QUERY_PROPERTY` mit `StorageDeviceTemperatureProperty`
//!    (dokumentiert, ohne Adminrechte, liefert auch die Geräteschwellen Warning/Critical).
//! 2. **NVMe:** dieselbe IOCTL mit `StorageDeviceProtocolSpecificProperty` → Log-Seite 02h
//!    „SMART / Health Information“ (512 Byte, NVMe-Spezifikation). Erst ohne Zugriffsrechte,
//!    bei „Zugriff verweigert“ mit Lese-/Schreibzugriff (geht nur mit Adminrechten).
//! 3. **SATA (ATA-SMART):** `SMART_RCV_DRIVE_DATA` (SMART READ DATA, 30 Attribute à 12 Byte).
//!    Der IOCTL verlangt laut seinem Code Lese- UND Schreibzugriff auf das Laufwerk – das gibt
//!    Windows nur Administratoren. Ohne Adminrechte: „nur mit Adminrechten“.
//!
//! Alle Parser sind reine Funktionen (getestet) und paniken nie: zu kurze Puffer sind ein
//! normaler Fehlerfall, 128-Bit-Zähler werden auf 64 Bit **gesättigt**, unplausible Werte
//! werden zu „nicht verfügbar“. Treiber, die die Abfragen nicht durchreichen (Intel RST/VMD,
//! RAID, USB-Gehäuse), sind normal und kein Fehler.
//!
//! Bewusst NICHT eingebaut: der PowerShell-Rückfall `Get-StorageReliabilityCounter` (siehe PR).

use crate::temps::{self, SensorKind, TempReading};
use crate::val::Val;
use serde::Serialize;

// ---------------------------------------------------------------------------
// Hilfen
// ---------------------------------------------------------------------------

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn i16_at(b: &[u8], o: usize) -> Option<i16> {
    Some(i16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
/// 128-Bit-Zähler (Little Endian) – NVMe zählt manche Werte so gross.
fn u128_at(b: &[u8], o: usize) -> Option<u128> {
    Some(u128::from_le_bytes(b.get(o..o + 16)?.try_into().ok()?))
}

/// 128 → 64 Bit: zu grosse Werte werden auf u64::MAX gesättigt statt abgeschnitten.
pub fn saturate(v: u128) -> u64 {
    u64::try_from(v).unwrap_or(u64::MAX)
}

/// Wert nur übernehmen, wenn er im plausiblen Bereich liegt.
fn plausible(v: u64, max: u64) -> Option<u64> {
    (v <= max).then_some(v)
}

// ---------------------------------------------------------------------------
// Temperatur-Deskriptor (StorageDeviceTemperatureProperty)
// ---------------------------------------------------------------------------

/// Temperatur und Geräteschwellen aus STORAGE_TEMPERATURE_DATA_DESCRIPTOR (ntddstor.h):
/// CriticalTemperature i16 @8, WarningTemperature i16 @10, InfoCount u16 @12,
/// TemperatureInfo[] ab @24, je 16 Byte (Index u16 @0, Temperature i16 @2). Alles in °C.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviceTemp {
    pub value: f32,
    pub warn: Option<f32>,
    pub crit: Option<f32>,
}

pub fn parse_temperature_descriptor(buf: &[u8]) -> Option<DeviceTemp> {
    let count = u16_at(buf, 12)?;
    if count == 0 {
        return None;
    }
    // Eintrag mit Index 0 (= Gesamttemperatur/„Composite“), sonst der erste
    let entries = (0..usize::from(count).min(32)).filter_map(|i| {
        let o = 24 + i * 16;
        Some((u16_at(buf, o)?, i16_at(buf, o + 2)?))
    });
    let entries: Vec<(u16, i16)> = entries.collect();
    let (_, t) = entries.iter().find(|(idx, _)| *idx == 0).or(entries.first())?;
    // 0 °C meldet ein Treiber, der den Wert nicht kennt
    if *t == 0 {
        return None;
    }
    let lim = |v: Option<i16>| v.filter(|&x| x > 0).map(f32::from);
    Some(DeviceTemp { value: f32::from(*t), warn: lim(i16_at(buf, 10)), crit: lim(i16_at(buf, 8)) })
}

// ---------------------------------------------------------------------------
// NVMe: SMART / Health Information (Log-Seite 02h)
// ---------------------------------------------------------------------------

/// Eingabe für IOCTL_STORAGE_QUERY_PROPERTY: STORAGE_PROPERTY_QUERY (PropertyId @0,
/// QueryType @4) und direkt dahinter (@8, „AdditionalParameters“) STORAGE_PROTOCOL_SPECIFIC_DATA
/// (10 × u32 = 40 Byte), danach Platz für die 512 Byte der Log-Seite.
pub const NVME_LOG_LEN: usize = 512;
const PROTOCOL_DATA_LEN: usize = 40;
const STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY: u32 = 50;
const PROTOCOL_TYPE_NVME: u32 = 3;
const NVME_DATA_TYPE_LOG_PAGE: u32 = 2;
const NVME_LOG_PAGE_HEALTH_INFO: u32 = 2;

pub fn nvme_health_query() -> Vec<u8> {
    let mut b = vec![0u8; 8 + PROTOCOL_DATA_LEN + NVME_LOG_LEN];
    let mut put = |o: usize, v: u32| b[o..o + 4].copy_from_slice(&v.to_le_bytes());
    put(0, STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY);
    put(4, 0); // PropertyStandardQuery
    put(8, PROTOCOL_TYPE_NVME);
    put(12, NVME_DATA_TYPE_LOG_PAGE);
    put(16, NVME_LOG_PAGE_HEALTH_INFO); // ProtocolDataRequestValue = Log-Seite
    put(20, 0); // ProtocolDataRequestSubValue
    put(24, PROTOCOL_DATA_LEN as u32); // ProtocolDataOffset (ab Beginn der Protokolldaten)
    put(28, NVME_LOG_LEN as u32); // ProtocolDataLength
    b
}

/// Nutzdaten aus STORAGE_PROTOCOL_DATA_DESCRIPTOR: Version @0, Size @4, ab @8 die
/// Protokolldaten (ProtocolDataOffset @8+16, ProtocolDataLength @8+20).
pub fn protocol_payload(out: &[u8]) -> Result<&[u8], String> {
    const BAD: &str = "Das Laufwerk hat eine unvollständige Antwort geliefert.";
    let offset = u32_at(out, 24).ok_or(BAD)? as usize;
    let len = u32_at(out, 28).ok_or(BAD)? as usize;
    if offset < PROTOCOL_DATA_LEN || len < NVME_LOG_LEN {
        return Err(BAD.into());
    }
    let start = 8usize.checked_add(offset).ok_or(BAD)?;
    out.get(start..start.checked_add(NVME_LOG_LEN).ok_or(BAD)?).ok_or_else(|| BAD.into())
}

/// Die wichtigen Felder der NVMe-Log-Seite (Offsets laut NVMe-Spezifikation 1.4, Fig. 194).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NvmeHealth {
    /// Byte 0
    pub critical_warning: u8,
    /// gesetzte Bits als Klartext
    pub critical_warnings: Vec<String>,
    /// Bytes 1–2, Kelvin → °C
    pub temperature_c: Option<f32>,
    /// Byte 3, % Reserve
    pub available_spare: Option<u8>,
    /// Byte 4
    pub spare_threshold: Option<u8>,
    /// Byte 5, % der vorgesehenen Lebensdauer verbraucht (kann über 100 gehen)
    pub percentage_used: u8,
    /// Bytes 32–47 bzw. 48–63: Dateneinheiten × 1000 × 512 Byte
    pub data_read_bytes: Option<u64>,
    pub data_written_bytes: Option<u64>,
    /// Bytes 112–127
    pub power_cycles: Option<u64>,
    /// Bytes 128–143
    pub power_on_hours: Option<u64>,
    /// Bytes 144–159
    pub unsafe_shutdowns: Option<u64>,
    /// Bytes 160–175
    pub media_errors: Option<u64>,
}

/// Grenzen für „plausibel“ (darüber ist es Datenmüll, z. B. alles 0xFF).
const MAX_HOURS: u64 = 1_000_000; // > 114 Jahre
const MAX_COUNT: u64 = 100_000_000;
/// Eine NVMe-„Dateneinheit“ = 1000 Sektoren à 512 Byte.
const NVME_DATA_UNIT: u128 = 512_000;

pub fn critical_warning_texts(bits: u8) -> Vec<String> {
    const TEXTS: [&str; 6] = [
        "Reserve unter der Schwelle des Herstellers",
        "Temperatur ausserhalb des zulässigen Bereichs",
        "Zuverlässigkeit beeinträchtigt (zu viele Fehler)",
        "Laufwerk nur noch lesbar",
        "Sicherung des flüchtigen Speichers ausgefallen",
        "Persistenter Speicherbereich nur noch lesbar",
    ];
    let mut out: Vec<String> = TEXTS.iter().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, t)| (*t).to_string()).collect();
    if bits & 0b1100_0000 != 0 {
        out.push(format!("Unbekannte Warnung (Bits 0x{:02X})", bits & 0b1100_0000));
    }
    out
}

pub fn parse_nvme_health(b: &[u8]) -> Result<NvmeHealth, String> {
    if b.len() < NVME_LOG_LEN {
        return Err(format!("Die SMART-Daten sind zu kurz ({} statt {NVME_LOG_LEN} Byte).", b.len()));
    }
    let counter = |o: usize, max: u64| u128_at(b, o).map(saturate).and_then(|v| plausible(v, max));
    let bytes = |o: usize| u128_at(b, o).map(|units| saturate(units.saturating_mul(NVME_DATA_UNIT)));
    let kelvin = u16_at(b, 1).unwrap_or(0);
    let temperature_c = if kelvin == 0 { None } else { temps::kelvin_to_c(f64::from(kelvin)).map(|c| c.round()) };
    let pct = |v: u8| (v <= 100).then_some(v);
    Ok(NvmeHealth {
        critical_warning: b[0],
        critical_warnings: critical_warning_texts(b[0]),
        temperature_c,
        available_spare: pct(b[3]),
        spare_threshold: pct(b[4]),
        percentage_used: b[5],
        data_read_bytes: bytes(32),
        data_written_bytes: bytes(48),
        power_cycles: counter(112, MAX_COUNT),
        power_on_hours: counter(128, MAX_HOURS),
        unsafe_shutdowns: counter(144, MAX_COUNT),
        media_errors: counter(160, u64::MAX),
    })
}

// ---------------------------------------------------------------------------
// ATA-SMART: Attribute (SMART READ DATA)
// ---------------------------------------------------------------------------

/// SENDCMDINPARAMS (ntdddisk.h, gepackt) für SMART READ DATA:
/// cBufferSize u32 @0, IDEREGS @4 (Features, SectorCount, SectorNumber, CylLow, CylHigh,
/// DriveHead, Command, Reserved), bDriveNumber @12, Rest 0. Gesendet werden 32 Byte
/// (sizeof − 1, das Byte bBuffer[1] zählt nicht mit).
pub const ATA_SMART_DATA_LEN: usize = 512;
pub fn ata_smart_read_cmd(drive: u32) -> Vec<u8> {
    let mut b = vec![0u8; 32];
    b[0..4].copy_from_slice(&(ATA_SMART_DATA_LEN as u32).to_le_bytes());
    b[4] = 0xD0; // READ_ATTRIBUTES (SMART READ DATA)
    b[5] = 1; // SectorCount
    b[6] = 1; // SectorNumber
    b[7] = 0x4F; // CylLow  (SMART-Signatur)
    b[8] = 0xC2; // CylHigh (SMART-Signatur)
    b[9] = 0xA0 | (((drive & 1) as u8) << 4); // DriveHead
    b[10] = 0xB0; // SMART_CMD
    b[12] = (drive & 0xFF) as u8;
    b
}

/// Ausgabe SENDCMDOUTPARAMS: cBufferSize u32 @0, DRIVERSTATUS @4 (bDriverError @4,
/// bIDEError @5), Daten ab @16.
pub fn ata_payload(out: &[u8]) -> Result<&[u8], String> {
    let driver_error = *out.get(4).ok_or("Leere Antwort des Laufwerks.")?;
    if driver_error != 0 {
        return Err(format!("Das Laufwerk lehnt die SMART-Abfrage ab (Fehler {driver_error})."));
    }
    out.get(16..16 + ATA_SMART_DATA_LEN).ok_or_else(|| "Die SMART-Daten sind zu kurz.".into())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AtaAttr {
    pub id: u8,
    pub name: &'static str,
    /// normalisierter Wert (meist 100 oder 200 = neu, sinkt mit Verschleiss)
    pub current: u8,
    pub worst: u8,
    /// Rohwert, 48 Bit
    pub raw: u64,
    /// ausgewerteter Rohwert (Stunden, °C, Anzahl); None = unplausibel/herstellerabhängig
    pub value: Option<u64>,
    /// Einheit zu `value`: "h" | "°C" | "" (Anzahl)
    pub unit: &'static str,
    /// einfache Markierung: "warn" | "err"
    pub mark: Option<&'static str>,
}

/// Die Attribute, die angezeigt werden (ID, Name). Andere werden ausgelassen.
pub const ATA_ATTRS: &[(u8, &str)] = &[
    (5, "Neu zugewiesene Sektoren"),
    (9, "Betriebsstunden"),
    (12, "Einschaltvorgänge"),
    (177, "Verschleiss (herstellerabhängig)"),
    (187, "Gemeldete, nicht korrigierbare Fehler"),
    (188, "Befehls-Zeitüberschreitungen"),
    (194, "Temperatur"),
    (196, "Neuzuweisungs-Ereignisse"),
    (197, "Ausstehende Sektoren"),
    (198, "Nicht korrigierbare Sektoren"),
    (199, "CRC-Fehler (Kabel/Schnittstelle)"),
    (231, "Restlebensdauer (herstellerabhängig)"),
    (233, "Medienverschleiss (herstellerabhängig)"),
    (241, "Geschriebene LBAs"),
];

/// SMART-Bewertung – **eine Quelle** für die SMART-Details (Infos) und die Checks (Etappe 3).
/// SATA: neu zugewiesene Sektoren (ID 5) ab 1 → gelb; ausstehende (197) oder nicht
/// korrigierbare Sektoren (198) ab 1 → rot (das Laufwerk kann Daten schon jetzt nicht lesen).
pub const ATA_ID_REALLOCATED: u8 = 5;
pub const ATA_ID_PENDING: u8 = 197;
pub const ATA_ID_UNCORRECTABLE: u8 = 198;
/// NVMe: ab diesem Verschleiss (% der vorgesehenen Lebensdauer, „Percentage Used“) gelb.
pub const NVME_WEAR_WARN_PCT: u8 = 90;

fn ata_value(id: u8, raw: u64) -> (Option<u64>, &'static str) {
    let low32 = raw & 0xFFFF_FFFF;
    match id {
        // Betriebsstunden: untere 32 Bit (manche Hersteller packen Minuten in die oberen Bytes)
        9 => (plausible(low32, MAX_HOURS), "h"),
        // Temperatur: unterstes Byte; 0 und 255 bedeuten „kein Wert“
        194 => {
            let t = raw & 0xFF;
            ((1..=150).contains(&t).then_some(t), "°C")
        }
        // Zähler: untere 32 Bit; alles 0xFFFFFFFF ist Datenmüll
        5 | 12 | 187 | 188 | 196 | 197 | 198 | 199 => (plausible(low32, MAX_COUNT), ""),
        241 => (Some(raw), ""),
        // 177/231/233: herstellerabhängig – der normalisierte Wert sagt mehr
        _ => (None, ""),
    }
}

fn ata_mark(id: u8, value: Option<u64>) -> Option<&'static str> {
    let v = value?;
    if v == 0 {
        return None;
    }
    match id {
        ATA_ID_REALLOCATED => Some("warn"),
        ATA_ID_PENDING | ATA_ID_UNCORRECTABLE => Some("err"),
        _ => None,
    }
}

/// 512 Byte SMART-Daten: Revision u16 @0, danach 30 Attribute à 12 Byte ab @2
/// (ID @0, Flags u16 @1, aktueller Wert @3, schlechtester @4, Rohwert 6 Byte @5).
pub fn parse_ata_attributes(b: &[u8]) -> Result<Vec<AtaAttr>, String> {
    if b.len() < 2 + 30 * 12 {
        return Err("Die SMART-Daten sind zu kurz.".into());
    }
    let mut out = Vec::new();
    for i in 0..30 {
        let e = &b[2 + i * 12..2 + i * 12 + 12];
        let id = e[0];
        let Some(&(_, name)) = ATA_ATTRS.iter().find(|(x, _)| *x == id) else { continue };
        if out.iter().any(|a: &AtaAttr| a.id == id) {
            continue; // doppelt gemeldet: erster Eintrag gilt
        }
        let mut raw = [0u8; 8];
        raw[..6].copy_from_slice(&e[5..11]);
        let raw = u64::from_le_bytes(raw);
        let (value, unit) = ata_value(id, raw);
        out.push(AtaAttr { id, name, current: e[3], worst: e[4], raw, value, unit, mark: ata_mark(id, value) });
    }
    out.sort_by_key(|a| a.id);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Ergebnis für das Frontend
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SmartMark {
    /// "warn" | "err"
    pub level: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartDetails {
    /// "nvme" | "ata"
    pub protocol: &'static str,
    pub nvme: Option<NvmeHealth>,
    pub ata: Option<Vec<AtaAttr>>,
    /// einfache Markierungen (je ein Satz)
    pub marks: Vec<SmartMark>,
}

pub fn nvme_marks(h: &NvmeHealth) -> Vec<SmartMark> {
    let mut out = Vec::new();
    if h.critical_warning != 0 {
        out.push(SmartMark { level: "err", text: format!("Das Laufwerk meldet eine kritische Warnung: {}.", h.critical_warnings.join(", ")) });
    }
    // Reserve unter der Schwelle – meist schon über Bit 0 der kritischen Warnung gemeldet,
    // hier zusätzlich direkt verglichen (manche Firmware setzt das Bit nicht)
    if let (Some(spare), Some(thr)) = (h.available_spare, h.spare_threshold) {
        if spare < thr && h.critical_warning & 1 == 0 {
            out.push(SmartMark { level: "err", text: format!("Die Reserve ({spare} %) liegt unter der Schwelle des Herstellers ({thr} %).") });
        }
    }
    if h.percentage_used >= 100 {
        out.push(SmartMark { level: "warn", text: "Laut Hersteller ist die vorgesehene Lebensdauer erreicht.".into() });
    } else if h.percentage_used >= NVME_WEAR_WARN_PCT {
        out.push(SmartMark { level: "warn", text: format!("{} % der vorgesehenen Lebensdauer sind verbraucht.", h.percentage_used) });
    }
    if let Some(n) = h.media_errors.filter(|&n| n > 0) {
        out.push(SmartMark { level: "warn", text: format!("Das Laufwerk hat {n} Medienfehler (Daten nicht lesbar) gezählt.") });
    }
    out
}

/// Gesamturteil aus den Markierungen: "err" vor "warn"; None = unauffällig.
pub fn worst_mark(marks: &[SmartMark]) -> Option<&'static str> {
    if marks.iter().any(|m| m.level == "err") {
        Some("err")
    } else if marks.is_empty() {
        None
    } else {
        Some("warn")
    }
}

pub fn ata_marks(attrs: &[AtaAttr]) -> Vec<SmartMark> {
    attrs
        .iter()
        .filter_map(|a| {
            let level = a.mark?;
            let n = a.value.unwrap_or(0);
            // Einzahl/Mehrzahl: „1 Sektor wurde …“ / „3 Sektoren wurden …“
            let one = n == 1;
            let sectors = if one { "1 Sektor".to_string() } else { format!("{n} Sektoren") };
            let text = match a.id {
                5 => format!("{sectors} {} bereits ersetzt (neu zugewiesen).", if one { "wurde" } else { "wurden" }),
                197 => format!("{sectors} {} zurzeit nicht lesbar und {} auf Neuzuweisung.", if one { "ist" } else { "sind" }, if one { "wartet" } else { "warten" }),
                _ => format!("{sectors} {} nicht korrigiert werden.", if one { "konnte" } else { "konnten" }),
            };
            Some(SmartMark { level, text })
        })
        .collect()
}

/// Verständlicher Grund für einen Windows-Fehlercode (5 = Zugriff verweigert behandelt der Aufrufer).
pub fn failure_reason(code: u32, kind: &str) -> String {
    if kind == "usb" {
        return "USB-Laufwerke geben diese Werte meist nicht an Windows weiter.".into();
    }
    if kind == "sd" {
        return "SD-Karten und eMMC-Speicher melden diese Werte nicht.".into();
    }
    match code {
        // ERROR_INVALID_FUNCTION, ERROR_NOT_SUPPORTED, ERROR_INVALID_PARAMETER, ERROR_IO_DEVICE
        1 | 50 | 87 | 1117 => "Der Treiber reicht diese Abfrage nicht durch (häufig bei Intel RST/VMD, RAID-Controllern und USB-Gehäusen).".into(),
        2 | 3 => "Das Laufwerk ist nicht mehr vorhanden.".into(),
        _ => format!("Abfrage fehlgeschlagen (Fehler {code})."),
    }
}

/// Temperatur fürs Laufwerk einordnen (Geräteschwellen haben Vorrang).
pub fn drive_reading(kind: &str, t: DeviceTemp) -> Val<TempReading> {
    let limits = temps::limits_for(SensorKind::for_disk(kind), t.warn, t.crit);
    temps::reading(t.value, limits).map(Val::ok).unwrap_or_else(|| Val::na("Das Laufwerk meldet einen unplausiblen Wert."))
}

// ---------------------------------------------------------------------------
// Windows: IOCTLs
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub(crate) mod imp {
    use super::*;
    use crate::winutil::{wide, NoErrorDialogs, OwnedHandle};
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{GetLastError, GENERIC_READ, GENERIC_WRITE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{IOCTL_STORAGE_QUERY_PROPERTY, SMART_RCV_DRIVE_DATA, StorageDeviceTemperatureProperty};

    // Die Byte-Offsets oben gegen die Strukturen von windows-sys prüfen (zur Kompilierzeit).
    const _: () = {
        use std::mem::{offset_of, size_of};
        use windows_sys::Win32::System::Ioctl::{
            SENDCMDINPARAMS, STORAGE_PROPERTY_QUERY, STORAGE_PROTOCOL_DATA_DESCRIPTOR, STORAGE_PROTOCOL_SPECIFIC_DATA, STORAGE_TEMPERATURE_DATA_DESCRIPTOR,
            STORAGE_TEMPERATURE_INFO,
        };
        assert!(offset_of!(STORAGE_PROPERTY_QUERY, AdditionalParameters) == 8);
        assert!(size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() == PROTOCOL_DATA_LEN);
        assert!(offset_of!(STORAGE_PROTOCOL_SPECIFIC_DATA, ProtocolDataOffset) == 16);
        assert!(offset_of!(STORAGE_PROTOCOL_DATA_DESCRIPTOR, ProtocolSpecificData) == 8);
        assert!(offset_of!(STORAGE_TEMPERATURE_DATA_DESCRIPTOR, CriticalTemperature) == 8);
        assert!(offset_of!(STORAGE_TEMPERATURE_DATA_DESCRIPTOR, WarningTemperature) == 10);
        assert!(offset_of!(STORAGE_TEMPERATURE_DATA_DESCRIPTOR, InfoCount) == 12);
        assert!(offset_of!(STORAGE_TEMPERATURE_DATA_DESCRIPTOR, TemperatureInfo) == 24);
        assert!(size_of::<STORAGE_TEMPERATURE_INFO>() == 16);
        assert!(offset_of!(STORAGE_TEMPERATURE_INFO, Temperature) == 2);
        assert!(size_of::<SENDCMDINPARAMS>() == 33);
        assert!(offset_of!(SENDCMDINPARAMS, bDriveNumber) == 12);
    };

    const ERROR_ACCESS_DENIED: u32 = 5;

    fn open(index: u32, access: u32) -> Result<OwnedHandle, u32> {
        let path = wide(&format!(r"\\.\PhysicalDrive{index}"));
        // SAFETY: path ist nullterminiert; der Handle schliesst sich über OwnedHandle.
        let h = unsafe { CreateFileW(path.as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut()) };
        // SAFETY: GetLastError direkt nach dem Aufruf.
        OwnedHandle::new(h).ok_or_else(|| unsafe { GetLastError() })
    }

    fn ioctl(h: &OwnedHandle, code: u32, input: &[u8], out_len: usize) -> Result<Vec<u8>, u32> {
        let mut out = vec![0u8; out_len];
        let mut got = 0u32;
        // SAFETY: Puffer haben die angegebenen Längen; synchron, ohne OVERLAPPED.
        let ok = unsafe {
            DeviceIoControl(h.0, code, input.as_ptr() as *const c_void, input.len() as u32, out.as_mut_ptr() as *mut c_void, out.len() as u32, &mut got, std::ptr::null_mut())
        };
        if ok == 0 {
            // SAFETY: GetLastError direkt nach dem Aufruf.
            return Err(unsafe { GetLastError() });
        }
        out.truncate((got as usize).min(out_len));
        Ok(out)
    }

    fn temperature_property(h: &OwnedHandle) -> Result<Option<DeviceTemp>, u32> {
        let mut q = vec![0u8; 12];
        q[0..4].copy_from_slice(&(StorageDeviceTemperatureProperty as u32).to_le_bytes());
        ioctl(h, IOCTL_STORAGE_QUERY_PROPERTY, &q, 1024).map(|b| parse_temperature_descriptor(&b))
    }

    /// NVMe-Log-Seite 02h. Erst ohne Zugriffsrechte, bei „Zugriff verweigert“ mit Lese-/
    /// Schreibzugriff (klappt nur mit Adminrechten).
    fn nvme_log(index: u32) -> Result<Vec<u8>, u32> {
        let query = nvme_health_query();
        let try_with = |access: u32| -> Result<Vec<u8>, u32> {
            let h = open(index, access)?;
            let out = ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &query, query.len())?;
            protocol_payload(&out).map(<[u8]>::to_vec).map_err(|_| 1117)
        };
        match try_with(0) {
            Err(ERROR_ACCESS_DENIED) if crate::system::is_admin() => try_with(GENERIC_READ | GENERIC_WRITE),
            other => other,
        }
    }

    /// ATA-SMART-Attribute (braucht Lese-/Schreibzugriff = Adminrechte).
    fn ata_smart(index: u32) -> Result<Vec<u8>, u32> {
        let h = open(index, GENERIC_READ | GENERIC_WRITE)?;
        let out = ioctl(&h, SMART_RCV_DRIVE_DATA, &ata_smart_read_cmd(index), 16 + ATA_SMART_DATA_LEN)?;
        ata_payload(&out).map(<[u8]>::to_vec).map_err(|_| 1117)
    }

    fn err_val<T>(code: u32, kind: &str) -> Val<T> {
        if code == ERROR_ACCESS_DENIED {
            Val::Admin
        } else {
            Val::na(failure_reason(code, kind))
        }
    }

    pub fn drive_temperature(index: u32, kind: &str) -> Val<TempReading> {
        if kind == "virtual" {
            return Val::na("Virtuelles Laufwerk – keine Temperatur.");
        }
        let _guard = NoErrorDialogs::new();
        // 1. dokumentierte Temperatur-Abfrage (ohne Adminrechte, mit Geräteschwellen)
        let first_err = match open(index, 0).and_then(|h| temperature_property(&h)) {
            Ok(Some(t)) => return drive_reading(kind, t),
            Ok(None) => 50,
            Err(e) => e,
        };
        // 2. NVMe: Composite Temperature aus der Log-Seite
        if kind == "nvme-ssd" {
            return match nvme_log(index).and_then(|b| parse_nvme_health(&b).map_err(|_| 1117)) {
                Ok(h) => match h.temperature_c {
                    Some(c) => drive_reading(kind, DeviceTemp { value: c, warn: None, crit: None }),
                    None => Val::na("Das Laufwerk meldet keine Temperatur."),
                },
                Err(e) => err_val(e, kind),
            };
        }
        // 3. SATA: Attribut 194 – nur mit Adminrechten versuchen
        if matches!(kind, "sata-ssd" | "hdd" | "ssd" | "unknown") {
            if !crate::system::is_admin() {
                return Val::Admin;
            }
            return match ata_smart(index).and_then(|b| parse_ata_attributes(&b).map_err(|_| 1117)) {
                Ok(attrs) => match attrs.iter().find(|a| a.id == 194).and_then(|a| a.value) {
                    Some(t) => drive_reading(kind, DeviceTemp { value: t as f32, warn: None, crit: None }),
                    None => Val::na("Das Laufwerk meldet keine Temperatur."),
                },
                Err(e) => err_val(e, kind),
            };
        }
        err_val(first_err, kind)
    }

    pub fn details(index: u32) -> Val<SmartDetails> {
        let _guard = NoErrorDialogs::new();
        let disks = match crate::storage::physical_disks() {
            Ok(d) => d,
            Err(e) => return Val::na(e),
        };
        let Some(disk) = disks.into_iter().find(|d| d.index == index) else {
            return Val::na("Das Laufwerk ist nicht mehr vorhanden.");
        };
        match disk.kind.as_str() {
            "virtual" => Val::na("Virtuelle Laufwerke haben keine SMART-Werte."),
            "nvme-ssd" => match nvme_log(index) {
                Ok(b) => match parse_nvme_health(&b) {
                    Ok(h) => Val::ok(SmartDetails { protocol: "nvme", marks: nvme_marks(&h), nvme: Some(h), ata: None }),
                    Err(e) => Val::na(e),
                },
                Err(e) => err_val(e, &disk.kind),
            },
            kind => match ata_smart(index) {
                Ok(b) => match parse_ata_attributes(&b) {
                    Ok(attrs) if attrs.is_empty() => Val::na("Das Laufwerk meldet keine der bekannten SMART-Attribute."),
                    Ok(attrs) => Val::ok(SmartDetails { protocol: "ata", marks: ata_marks(&attrs), ata: Some(attrs), nvme: None }),
                    Err(e) => Val::na(e),
                },
                Err(e) => err_val(e, kind),
            },
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod imp {
    use super::{SmartDetails, TempReading};
    use crate::val::Val;
    pub fn drive_temperature(_index: u32, _kind: &str) -> Val<TempReading> {
        Val::na("Nur unter Windows verfügbar.")
    }
    pub fn details(_index: u32) -> Val<SmartDetails> {
        Val::na("Nur unter Windows verfügbar.")
    }
}

pub use imp::drive_temperature;

/// SMART-Details eines Laufwerks – erst beim Aufklappen geladen (lazy).
#[tauri::command]
pub async fn smart_details(index: u32) -> Result<Val<SmartDetails>, String> {
    if index > 63 {
        return Err("Ungültige Laufwerksnummer.".into());
    }
    crate::blocking(move || Ok(imp::details(index))).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Log-Seite mit Beispielwerten bauen (Offsets laut NVMe-Spezifikation).
    fn nvme_page() -> Vec<u8> {
        let mut b = vec![0u8; 512];
        b[0] = 0;
        b[1..3].copy_from_slice(&313u16.to_le_bytes()); // 313 K = 40 °C
        b[3] = 100;
        b[4] = 10;
        b[5] = 3;
        let mut put = |o: usize, v: u128| b[o..o + 16].copy_from_slice(&v.to_le_bytes());
        put(32, 2_000_000); // gelesen: 2 Mio. Einheiten = 1,024 TB
        put(48, 30_000_000); // geschrieben: 15,36 TB
        put(112, 1_234);
        put(128, 5_678);
        put(144, 42);
        put(160, 0);
        b
    }

    #[test]
    fn nvme_log_seite() {
        let h = parse_nvme_health(&nvme_page()).unwrap();
        assert_eq!(h.temperature_c, Some(40.0));
        assert_eq!(h.available_spare, Some(100));
        assert_eq!(h.spare_threshold, Some(10));
        assert_eq!(h.percentage_used, 3);
        assert_eq!(h.data_read_bytes, Some(1_024_000_000_000));
        assert_eq!(h.data_written_bytes, Some(15_360_000_000_000));
        assert_eq!(h.power_cycles, Some(1_234));
        assert_eq!(h.power_on_hours, Some(5_678));
        assert_eq!(h.unsafe_shutdowns, Some(42));
        assert_eq!(h.media_errors, Some(0));
        assert!(h.critical_warnings.is_empty());
        assert!(nvme_marks(&h).is_empty());
    }

    #[test]
    fn nvme_zu_kurz_und_muell() {
        assert!(parse_nvme_health(&[]).is_err());
        assert!(parse_nvme_health(&nvme_page()[..511]).is_err());
        // Alles 0xFF: nichts darf paniken, Zähler unplausibel → None, Bytes gesättigt
        let h = parse_nvme_health(&[0xFF; 512]).unwrap();
        assert_eq!(h.power_on_hours, None);
        assert_eq!(h.power_cycles, None);
        assert_eq!(h.data_written_bytes, Some(u64::MAX), "128-Bit-Wert sättigt statt überzulaufen");
        assert_eq!(h.media_errors, Some(u64::MAX));
        assert_eq!(h.available_spare, None, "255 % Reserve ist unplausibel");
        assert_eq!(h.temperature_c, None, "65535 K ist unplausibel");
        assert_eq!(h.critical_warnings.len(), 7, "6 bekannte Bits + Hinweis auf unbekannte");
        // Temperatur 0 = nicht unterstützt
        let mut p = nvme_page();
        p[1] = 0;
        p[2] = 0;
        assert_eq!(parse_nvme_health(&p).unwrap().temperature_c, None);
    }

    #[test]
    fn nvme_128_bit_grenzen() {
        let mut p = nvme_page();
        // genau u64::MAX Stunden → unplausibel; u64::MAX + 1 → gesättigt, ebenfalls unplausibel
        p[128..144].copy_from_slice(&(u128::from(u64::MAX) + 1).to_le_bytes());
        assert_eq!(parse_nvme_health(&p).unwrap().power_on_hours, None);
        p[160..176].copy_from_slice(&(u128::from(u64::MAX) + 5).to_le_bytes());
        assert_eq!(parse_nvme_health(&p).unwrap().media_errors, Some(u64::MAX));
        assert_eq!(saturate(u128::MAX), u64::MAX);
        assert_eq!(saturate(7), 7);
    }

    #[test]
    fn nvme_kritische_warnung() {
        assert_eq!(critical_warning_texts(0b0000_0001), vec!["Reserve unter der Schwelle des Herstellers".to_string()]);
        assert_eq!(critical_warning_texts(0b0000_1010).len(), 2);
        let mut p = nvme_page();
        p[0] = 0b0000_0100;
        p[5] = 104;
        let h = parse_nvme_health(&p).unwrap();
        let marks = nvme_marks(&h);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].level, "err");
        assert!(marks[0].text.contains("Zuverlässigkeit"));
        assert_eq!(marks[1].level, "warn", "über 100 % verbraucht");
    }

    #[test]
    fn nvme_schwellen_grenzen() {
        let mark_of = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut p = nvme_page();
            f(&mut p);
            nvme_marks(&parse_nvme_health(&p).unwrap())
        };
        // Verschleiss: 89 % unauffällig, 90 % gelb
        assert!(mark_of(&|p| p[5] = 89).is_empty());
        let m = mark_of(&|p| p[5] = NVME_WEAR_WARN_PCT);
        assert_eq!((m.len(), m[0].level), (1, "warn"));
        // Medienfehler: 0 unauffällig, 1 gelb
        let m = mark_of(&|p| p[160..176].copy_from_slice(&1u128.to_le_bytes()));
        assert_eq!((m.len(), m[0].level), (1, "warn"));
        // Reserve: gleich Schwelle unauffällig, darunter rot (auch ohne gesetztes Bit)
        assert!(mark_of(&|p| p[3] = 10).is_empty());
        let m = mark_of(&|p| p[3] = 9);
        assert_eq!((m.len(), m[0].level), (1, "err"));
        // mit Bit 0 nicht doppelt
        let m = mark_of(&|p| {
            p[3] = 9;
            p[0] = 1;
        });
        assert_eq!(m.len(), 1);
        assert_eq!(worst_mark(&m), Some("err"));
    }

    #[test]
    fn nvme_abfrage_und_antwort() {
        let q = nvme_health_query();
        assert_eq!(q.len(), 8 + 40 + 512);
        assert_eq!(u32_at(&q, 0), Some(50), "StorageDeviceProtocolSpecificProperty");
        assert_eq!(u32_at(&q, 8), Some(3), "ProtocolTypeNvme");
        assert_eq!(u32_at(&q, 12), Some(2), "NVMeDataTypeLogPage");
        assert_eq!(u32_at(&q, 16), Some(2), "Log-Seite 02h");
        assert_eq!(u32_at(&q, 24), Some(40));
        assert_eq!(u32_at(&q, 28), Some(512));
        // Antwort: Deskriptor (8 Byte) + Protokolldaten (40) + Log (512)
        let mut out = q.clone();
        out[8 + 40..].copy_from_slice(&nvme_page());
        let payload = protocol_payload(&out).unwrap();
        assert_eq!(payload.len(), 512);
        assert_eq!(parse_nvme_health(payload).unwrap().power_on_hours, Some(5_678));
        // kaputte Antworten
        assert!(protocol_payload(&out[..100]).is_err(), "abgeschnitten");
        let mut bad = out.clone();
        bad[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(protocol_payload(&bad).is_err(), "Offset ausserhalb");
        let mut small = out.clone();
        small[28..32].copy_from_slice(&16u32.to_le_bytes());
        assert!(protocol_payload(&small).is_err(), "Länge zu klein");
        assert!(protocol_payload(&[]).is_err());
    }

    fn temp_descriptor(crit: i16, warn: i16, temps: &[(u16, i16)]) -> Vec<u8> {
        let mut b = vec![0u8; 24 + temps.len() * 16];
        b[8..10].copy_from_slice(&crit.to_le_bytes());
        b[10..12].copy_from_slice(&warn.to_le_bytes());
        b[12..14].copy_from_slice(&(temps.len() as u16).to_le_bytes());
        for (i, (idx, t)) in temps.iter().enumerate() {
            b[24 + i * 16..26 + i * 16].copy_from_slice(&idx.to_le_bytes());
            b[26 + i * 16..28 + i * 16].copy_from_slice(&t.to_le_bytes());
        }
        b
    }

    #[test]
    fn temperatur_deskriptor() {
        let t = parse_temperature_descriptor(&temp_descriptor(88, 84, &[(0, 41), (1, 39)])).unwrap();
        assert_eq!(t, DeviceTemp { value: 41.0, warn: Some(84.0), crit: Some(88.0) });
        let t = parse_temperature_descriptor(&temp_descriptor(0, 0, &[(1, 39), (0, 44)])).unwrap();
        assert_eq!((t.value, t.warn, t.crit), (44.0, None, None), "Index 0 gewinnt, Schwellen 0 = keine");
        assert_eq!(parse_temperature_descriptor(&temp_descriptor(0, 0, &[])), None, "keine Einträge");
        assert_eq!(parse_temperature_descriptor(&temp_descriptor(0, 0, &[(0, 0)])), None, "0 °C = unbekannt");
        assert_eq!(parse_temperature_descriptor(&[0u8; 10]), None, "zu kurz");
        let mut cut = temp_descriptor(88, 84, &[(0, 41)]);
        cut.truncate(26);
        assert_eq!(parse_temperature_descriptor(&cut), None, "Eintrag abgeschnitten");
        // Geräteschwellen werden für die Farbe benutzt
        let r = drive_reading("nvme-ssd", DeviceTemp { value: 70.0, warn: Some(84.0), crit: Some(88.0) });
        assert_eq!(r.value().unwrap().level, "ok");
        let r = drive_reading("nvme-ssd", DeviceTemp { value: 70.0, warn: None, crit: None });
        assert_eq!(r.value().unwrap().level, "warm", "ohne Geräteschwellen: Standard 65 °C");
        let r = drive_reading("hdd", DeviceTemp { value: 200.0, warn: None, crit: None });
        assert!(matches!(r, Val::Na { .. }));
    }

    fn ata_page(attrs: &[(u8, u8, u64)]) -> Vec<u8> {
        let mut b = vec![0u8; 512];
        for (i, (id, cur, raw)) in attrs.iter().enumerate() {
            let o = 2 + i * 12;
            b[o] = *id;
            b[o + 3] = *cur;
            b[o + 4] = *cur;
            b[o + 5..o + 11].copy_from_slice(&raw.to_le_bytes()[..6]);
        }
        b
    }

    #[test]
    fn ata_attribute() {
        let page = ata_page(&[(9, 98, 12_345), (194, 66, 0x0028_0012_0024), (5, 100, 0), (12, 99, 800), (1, 100, 7), (241, 99, 0xFFFF_FFFF_FFFF)]);
        let attrs = parse_ata_attributes(&page).unwrap();
        assert_eq!(attrs.iter().map(|a| a.id).collect::<Vec<_>>(), vec![5, 9, 12, 194, 241], "nur bekannte, sortiert");
        let get = |id| attrs.iter().find(|a| a.id == id).unwrap();
        assert_eq!(get(9).value, Some(12_345));
        assert_eq!(get(9).unit, "h");
        assert_eq!(get(194).value, Some(36), "Temperatur im untersten Byte (min/max darüber)");
        assert_eq!(get(5).mark, None);
        assert_eq!(get(241).raw, 0xFFFF_FFFF_FFFF, "48 Bit");
        assert!(ata_marks(&attrs).is_empty());
    }

    #[test]
    fn ata_markierung() {
        let attrs = parse_ata_attributes(&ata_page(&[(5, 100, 8), (197, 100, 12), (198, 100, 1)])).unwrap();
        let get = |id| attrs.iter().find(|a| a.id == id).unwrap();
        assert_eq!(get(5).mark, Some("warn"), "neu zugewiesene Sektoren: nur gelb");
        assert_eq!(get(197).mark, Some("err"), "ausstehende Sektoren ab 1 rot");
        assert_eq!(get(198).mark, Some("err"), "nicht korrigierbare Sektoren ab 1 rot");
        let marks = ata_marks(&attrs);
        assert_eq!(marks.len(), 3);
        assert!(marks[0].text.starts_with("8 Sektoren"));
        assert_eq!(worst_mark(&marks), Some("err"));
        let big = parse_ata_attributes(&ata_page(&[(5, 1, 150)])).unwrap();
        assert_eq!(big[0].mark, Some("warn"), "auch viele neu zugewiesene Sektoren bleiben gelb");
        assert_eq!(worst_mark(&ata_marks(&big)), Some("warn"));
        let ok = parse_ata_attributes(&ata_page(&[(5, 100, 0), (197, 100, 0), (198, 100, 0)])).unwrap();
        assert!(ok.iter().all(|a| a.mark.is_none()));
        assert_eq!(worst_mark(&ata_marks(&ok)), None);
    }

    #[test]
    fn ata_grenzfaelle() {
        assert!(parse_ata_attributes(&[0u8; 100]).is_err(), "zu kurz");
        // 0 und 255 bei der Temperatur = kein Wert
        let a = parse_ata_attributes(&ata_page(&[(194, 100, 0)])).unwrap();
        assert_eq!(a[0].value, None);
        let a = parse_ata_attributes(&ata_page(&[(194, 100, 255)])).unwrap();
        assert_eq!(a[0].value, None);
        // Betriebsstunden alles 0xFF → unplausibel, keine Panik
        let a = parse_ata_attributes(&ata_page(&[(9, 100, 0xFFFF_FFFF_FFFF), (197, 100, 0xFFFF_FFFF_FFFF)])).unwrap();
        assert_eq!(a[0].value, None);
        assert_eq!(a[1].value, None);
        assert_eq!(a[1].mark, None, "unplausibler Zähler wird nicht markiert");
        // doppelte ID: erster Eintrag gilt
        let a = parse_ata_attributes(&ata_page(&[(9, 100, 10), (9, 100, 20)])).unwrap();
        assert_eq!((a.len(), a[0].value), (1, Some(10)));
        // Leere Seite → keine Attribute
        assert!(parse_ata_attributes(&[0u8; 512]).unwrap().is_empty());
    }

    #[test]
    fn ata_befehl_und_antwort() {
        let cmd = ata_smart_read_cmd(1);
        assert_eq!(cmd.len(), 32);
        assert_eq!(u32_at(&cmd, 0), Some(512));
        assert_eq!((cmd[4], cmd[7], cmd[8], cmd[10]), (0xD0, 0x4F, 0xC2, 0xB0));
        assert_eq!(cmd[9], 0xB0, "Laufwerk 1 → Bit 4 gesetzt");
        assert_eq!(ata_smart_read_cmd(0)[9], 0xA0);
        let mut out = vec![0u8; 16 + 512];
        out[16..].copy_from_slice(&ata_page(&[(9, 100, 5)]));
        assert_eq!(ata_payload(&out).unwrap().len(), 512);
        out[4] = 1;
        assert!(ata_payload(&out).is_err(), "Treiberfehler");
        assert!(ata_payload(&[0u8; 20]).is_err());
        assert!(ata_payload(&[]).is_err());
    }

    #[test]
    fn fehlergruende() {
        assert!(failure_reason(1, "nvme-ssd").contains("RST/VMD"), "Fehler 1 bei Intel RST/VMD");
        assert!(failure_reason(50, "sata-ssd").contains("Treiber"));
        assert!(failure_reason(1, "usb").contains("USB"));
        assert!(failure_reason(1, "sd").contains("SD-Karten"));
        assert_eq!(failure_reason(1234, "hdd"), "Abfrage fehlgeschlagen (Fehler 1234).");
    }

    #[test]
    fn json_format() {
        let h = parse_nvme_health(&nvme_page()).unwrap();
        let d = SmartDetails { protocol: "nvme", marks: vec![], nvme: Some(h), ata: None };
        let json = serde_json::to_string(&Val::ok(d)).unwrap();
        assert!(json.contains(r#""powerOnHours":5678"#), "{json}");
        assert!(json.contains(r#""protocol":"nvme""#));
    }
}
