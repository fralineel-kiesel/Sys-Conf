//! SMBIOS-Tabelle selbst lesen (ohne WMI, ohne Adminrechte).
//!
//! Windows liefert die rohe Tabelle über `GetSystemFirmwareTable('RSMB', 0)`.
//! Aufbau (DMTF-Spezifikation DSP0134):
//! * 8 Byte Kopf `RawSMBIOSData` (Version, Länge), dann die Strukturen.
//! * Jede Struktur: Typ (1 Byte), Länge des festen Teils (1 Byte), Handle (2 Byte),
//!   der Rest des festen Teils, danach ein Bereich mit Zeichenketten, jede mit 0 beendet,
//!   der ganze Bereich mit einer zusätzlichen 0 (also „Doppel-Null“).
//! * Im festen Teil verweist ein Byte auf eine Zeichenkette: 1 = erste, 0 = keine.
//!
//! Gebraucht werden die Typen 0 (BIOS), 1 (System), 2 (Mainboard), 3 (Gehäuse),
//! 4 (Prozessor), 16 (Speicher-Array) und 17 (Speicherriegel).
//!
//! WICHTIG: Firmware ist oft fehlerhaft. Der Parser prüft jeden Zugriff (keine Panics,
//! kein `unwrap`), bricht bei abgeschnittenen Daten sauber ab und liefert, was lesbar war.

/// Höchstzahl Strukturen – Schutz gegen kaputte Tabellen mit Endlosschleifen.
const MAX_STRUCTURES: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct Structure {
    pub kind: u8,
    pub handle: u16,
    /// fester Teil inkl. 4 Byte Kopf (Offsets wie in der Spezifikation)
    pub data: Vec<u8>,
    pub strings: Vec<String>,
}

impl Structure {
    pub fn byte(&self, off: usize) -> Option<u8> {
        self.data.get(off).copied()
    }
    pub fn word(&self, off: usize) -> Option<u16> {
        Some(u16::from_le_bytes([*self.data.get(off)?, *self.data.get(off + 1)?]))
    }
    pub fn dword(&self, off: usize) -> Option<u32> {
        let b = self.data.get(off..off + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// Zeichenkette, auf die das Byte bei `off` verweist (None = keine oder fehlt).
    pub fn string(&self, off: usize) -> Option<String> {
        let idx = self.byte(off)? as usize;
        if idx == 0 {
            return None;
        }
        self.strings.get(idx - 1).cloned()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub major: u8,
    pub minor: u8,
    pub structures: Vec<Structure>,
}

impl Table {
    pub fn of_kind(&self, kind: u8) -> impl Iterator<Item = &Structure> {
        self.structures.iter().filter(move |s| s.kind == kind)
    }
    pub fn first(&self, kind: u8) -> Option<&Structure> {
        self.of_kind(kind).next()
    }
}

/// Rohdaten von GetSystemFirmwareTable('RSMB') (mit 8-Byte-Kopf) zerlegen.
pub fn parse_raw(buf: &[u8]) -> Result<Table, String> {
    if buf.len() < 8 {
        return Err("SMBIOS-Tabelle ist zu kurz.".into());
    }
    let major = buf[1];
    let minor = buf[2];
    let len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
    // Angegebene Länge nie über das Ende des Puffers hinaus lesen
    let end = 8usize.saturating_add(len).min(buf.len());
    Ok(Table { major, minor, structures: parse_structures(&buf[8..end]) })
}

/// Die Strukturen nacheinander lesen. Abgeschnittenes am Ende wird verworfen.
pub fn parse_structures(data: &[u8]) -> Vec<Structure> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 4 <= data.len() && out.len() < MAX_STRUCTURES {
        let kind = data[pos];
        let len = data[pos + 1] as usize;
        let handle = u16::from_le_bytes([data[pos + 2], data[pos + 3]]);
        // Fester Teil kürzer als der Kopf oder über das Ende hinaus → kaputt, aufhören
        if len < 4 || pos + len > data.len() {
            break;
        }
        let strings_start = pos + len;
        // Ende des String-Bereichs suchen: zwei Nullbytes hintereinander
        let mut i = strings_start;
        let (strings_end, next) = loop {
            if i + 1 >= data.len() {
                // Doppel-Null fehlt (abgeschnitten): Struktur nehmen, danach aufhören
                break (data.len(), data.len());
            }
            if data[i] == 0 && data[i + 1] == 0 {
                break (i, i + 2);
            }
            i += 1;
        };
        let strings = if strings_end > strings_start {
            data[strings_start..strings_end]
                .split(|&b| b == 0)
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .collect()
        } else {
            Vec::new()
        };
        out.push(Structure { kind, handle, data: data[pos..pos + len].to_vec(), strings });
        if kind == 127 {
            break; // Ende der Tabelle
        }
        pos = next;
    }
    out
}

// ---------------------------------------------------------------------------
// Auswertung der einzelnen Typen
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bios {
    pub vendor: Option<String>,
    pub version: Option<String>,
    /// Rohtext, z. B. "03/14/2024"
    pub date: Option<String>,
}

/// Typ 0: BIOS/UEFI (Hersteller 0x04, Version 0x05, Datum 0x08).
pub fn bios(t: &Table) -> Bios {
    let Some(s) = t.first(0) else { return Bios::default() };
    Bios { vendor: s.string(0x04), version: s.string(0x05), date: s.string(0x08) }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct System {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub serial: Option<String>,
    pub sku: Option<String>,
    pub family: Option<String>,
}

/// Typ 1: System (Hersteller 0x04, Modell 0x05, Version 0x06, Seriennummer 0x07, SKU 0x19, Familie 0x1A).
pub fn system(t: &Table) -> System {
    let Some(s) = t.first(1) else { return System::default() };
    System {
        manufacturer: s.string(0x04),
        product: s.string(0x05),
        version: s.string(0x06),
        serial: s.string(0x07),
        sku: s.string(0x19),
        family: s.string(0x1A),
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Board {
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub serial: Option<String>,
}

/// Typ 2: Mainboard (Hersteller 0x04, Modell 0x05, Version 0x06, Seriennummer 0x07).
pub fn board(t: &Table) -> Board {
    let Some(s) = t.first(2) else { return Board::default() };
    Board { manufacturer: s.string(0x04), product: s.string(0x05), version: s.string(0x06), serial: s.string(0x07) }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chassis {
    pub manufacturer: Option<String>,
    /// Gehäusetyp (Bit 7 = Schloss, wird entfernt)
    pub kind: Option<u8>,
    pub serial: Option<String>,
}

/// Typ 3: Gehäuse (Hersteller 0x04, Typ 0x05, Seriennummer 0x07).
pub fn chassis(t: &Table) -> Chassis {
    let Some(s) = t.first(3) else { return Chassis::default() };
    Chassis { manufacturer: s.string(0x04), kind: s.byte(0x05).map(|b| b & 0x7F), serial: s.string(0x07) }
}

/// Gehäusetyp → deutscher Name (SMBIOS 7.4.1). None = unbekannt/„Other“.
pub fn chassis_label(kind: u8) -> Option<&'static str> {
    Some(match kind {
        3 => "Desktop",
        4 => "Desktop (flach)",
        5 => "Pizza-Box",
        6 => "Mini-Tower",
        7 => "Tower",
        8 => "Tragbar",
        9 => "Laptop",
        10 => "Notebook",
        11 => "Handheld",
        12 => "Dockingstation",
        13 => "All-in-One",
        14 => "Subnotebook",
        15 => "Platzsparend (SFF)",
        16 => "Lunchbox",
        17 => "Server",
        23 => "Rack",
        24 => "Kompakt-PC",
        30 => "Tablet",
        31 => "Convertible",
        32 => "Detachable (2-in-1)",
        33 => "IoT-Gateway",
        34 => "Embedded-PC",
        35 => "Mini-PC",
        36 => "Stick-PC",
        _ => return None,
    })
}

/// Gehört der Gehäusetyp zu einem tragbaren Gerät (Laptop-Symbol, Akku erwartet)?
pub fn chassis_is_portable(kind: u8) -> bool {
    matches!(kind, 8 | 9 | 10 | 11 | 14 | 30 | 31 | 32)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Processor {
    /// MHz, meist der Basistakt
    pub current_speed: Option<u32>,
    pub max_speed: Option<u32>,
}

/// Typ 4: Prozessor (Max. Takt 0x14, aktueller Takt 0x16 – beide in MHz, 0 = unbekannt).
pub fn processor(t: &Table) -> Processor {
    let Some(s) = t.first(4) else { return Processor::default() };
    let mhz = |off| s.word(off).filter(|&v| v != 0 && v != 0xFFFF).map(u32::from);
    Processor { current_speed: mhz(0x16), max_speed: mhz(0x14) }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MemoryDevice {
    pub locator: Option<String>,
    pub bank: Option<String>,
    /// MB; Some(0) = Steckplatz leer, None = unbekannt
    pub size_mb: Option<u64>,
    pub form_factor: u8,
    pub mem_type: u8,
    /// MT/s laut Riegel (maximal)
    pub speed: Option<u32>,
    /// MT/s, wie er gerade läuft
    pub configured_speed: Option<u32>,
    pub manufacturer: Option<String>,
    pub serial: Option<String>,
    pub part_number: Option<String>,
}

/// Grösse eines Riegels (Typ 17, Offset 0x0C und ggf. 0x1C) in MB.
fn memory_size(s: &Structure) -> Option<u64> {
    let raw = s.word(0x0C)?;
    match raw {
        0 => Some(0),
        0xFFFF => None,
        // 0x7FFF = Grösse steht im erweiterten Feld (ab 32 GB)
        0x7FFF => s.dword(0x1C).map(|v| u64::from(v & 0x7FFF_FFFF)),
        // Bit 15 gesetzt = Angabe in KB
        v if v & 0x8000 != 0 => Some(u64::from(v & 0x7FFF) / 1024),
        v => Some(u64::from(v)),
    }
}

/// Takt: 16-Bit-Feld, 0xFFFF = Wert steht im 32-Bit-Feld `ext`. 0 = unbekannt.
fn memory_speed(s: &Structure, off: usize, ext: usize) -> Option<u32> {
    match s.word(off)? {
        0 => None,
        0xFFFF => s.dword(ext).filter(|&v| v != 0),
        v => Some(u32::from(v)),
    }
}

/// Typ 17: alle Speicher-Steckplätze des System-Arbeitsspeichers.
/// Typ 16 (Array) mit „Use = 3“ (Systemspeicher) bestimmt, welche Riegel dazugehören –
/// so zählen z. B. Cache- oder Grafikspeicher-Arrays nicht als Steckplätze.
pub fn memory_devices(t: &Table) -> Vec<MemoryDevice> {
    let system_arrays: Vec<u16> = t.of_kind(16).filter(|s| s.byte(0x05) == Some(3)).map(|s| s.handle).collect();
    t.of_kind(17)
        .filter(|s| match s.word(0x04) {
            // Ohne passendes Array (oder ohne Typ 16 überhaupt) im Zweifel mitzählen
            Some(array) if !system_arrays.is_empty() => system_arrays.contains(&array),
            _ => true,
        })
        .map(|s| MemoryDevice {
            locator: s.string(0x10),
            bank: s.string(0x11),
            size_mb: memory_size(s),
            form_factor: s.byte(0x0E).unwrap_or(0),
            mem_type: s.byte(0x12).unwrap_or(0),
            speed: memory_speed(s, 0x15, 0x54),
            configured_speed: memory_speed(s, 0x20, 0x58),
            manufacturer: s.string(0x17),
            serial: s.string(0x18),
            part_number: s.string(0x1A),
        })
        .collect()
}

/// Speichertyp (Typ 17, Offset 0x12) → Name.
pub fn memory_type_label(t: u8) -> Option<&'static str> {
    Some(match t {
        0x0F => "SDRAM",
        0x12 => "DDR",
        0x13 => "DDR2",
        0x14 => "DDR2 FB-DIMM",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x20 => "HBM",
        0x21 => "HBM2",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        0x24 => "HBM3",
        _ => return None,
    })
}

/// Bauform (Typ 17, Offset 0x0E) → Name.
pub fn form_factor_label(f: u8) -> Option<&'static str> {
    Some(match f {
        0x09 => "DIMM",
        0x0B => "Chips auf der Platine",
        0x0C => "RIMM",
        0x0D => "SO-DIMM",
        0x0F => "FB-DIMM",
        0x10 => "Die",
        0x11 => "CAMM",
        _ => return None,
    })
}

/// Fest verlöteter Speicher? (wichtig bei Aufrüstfragen)
/// LPDDR ist immer verlötet; dazu die Bauformen „Row of chips“/„Die“ und Steckplätze,
/// die der Hersteller „Onboard“/„soldered“ nennt.
pub fn is_soldered(d: &MemoryDevice) -> bool {
    let lp = matches!(d.mem_type, 0x1B..=0x1E | 0x23);
    let chips = matches!(d.form_factor, 0x0B | 0x10);
    let named = [&d.locator, &d.bank]
        .iter()
        .filter_map(|s| s.as_deref())
        .any(|s| {
            let l = s.to_lowercase();
            l.contains("onboard") || l.contains("on board") || l.contains("soldered")
        });
    lp || chips || named
}

/// BIOS-Datum "MM/DD/YYYY" (manchmal "MM/DD/YY") → "YYYY-MM-DD". Unlesbares → None.
pub fn bios_date_iso(raw: &str) -> Option<String> {
    let parts: Vec<&str> = raw.trim().split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    let m: u32 = parts[0].trim().parse().ok()?;
    let d: u32 = parts[1].trim().parse().ok()?;
    let mut y: u32 = parts[2].trim().parse().ok()?;
    if parts[2].trim().len() == 2 {
        y += if y >= 80 { 1900 } else { 2000 };
    }
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1980..=2100).contains(&y) {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// Rohtabelle von Windows lesen (GetSystemFirmwareTable 'RSMB').
#[cfg(windows)]
pub fn read() -> Result<Table, String> {
    use windows_sys::Win32::System::SystemInformation::GetSystemFirmwareTable;
    // Signatur 'RSMB' als Zahl (Bytes in dieser Reihenfolge, wie in der Doku)
    const RSMB: u32 = u32::from_be_bytes(*b"RSMB");
    // SAFETY: Erster Aufruf ohne Puffer fragt nur die Grösse ab.
    let size = unsafe { GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0) };
    if size == 0 {
        return Err("Die Firmware-Tabelle (SMBIOS) ist nicht lesbar.".into());
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: buf ist `size` Bytes gross.
    let got = unsafe { GetSystemFirmwareTable(RSMB, 0, buf.as_mut_ptr().cast(), size) };
    if got == 0 || got > size {
        return Err("Die Firmware-Tabelle (SMBIOS) ist nicht lesbar.".into());
    }
    buf.truncate(got as usize);
    parse_raw(&buf)
}

#[cfg(not(windows))]
pub fn read() -> Result<Table, String> {
    Err("SMBIOS lesen gibt es nur unter Windows.".into())
}

/// Einmal pro Programmlauf lesen (die Tabelle ändert sich nie) – mehrere Reiter brauchen sie.
pub fn cached() -> Result<&'static Table, String> {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Result<Table, String>> = OnceLock::new();
    TABLE.get_or_init(read).as_ref().map_err(Clone::clone)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Struktur bauen: Typ, Handle, fester Teil NACH dem 4-Byte-Kopf, Zeichenketten.
    pub fn st(kind: u8, handle: u16, body: &[u8], strings: &[&str]) -> Vec<u8> {
        let mut v = vec![kind, (body.len() + 4) as u8];
        v.extend_from_slice(&handle.to_le_bytes());
        v.extend_from_slice(body);
        if strings.is_empty() {
            v.extend_from_slice(&[0, 0]);
        } else {
            for s in strings {
                v.extend_from_slice(s.as_bytes());
                v.push(0);
            }
            v.push(0);
        }
        v
    }

    /// Mit 8-Byte-Kopf (wie von GetSystemFirmwareTable) umhüllen.
    pub fn raw(structs: &[Vec<u8>]) -> Vec<u8> {
        let data: Vec<u8> = structs.concat();
        let mut v = vec![0, 3, 4, 0];
        v.extend_from_slice(&(data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    /// Typ 17 mit allen Feldern bis 0x5C.
    pub fn mem17(array: u16, size: u16, ext_size: u32, form: u8, kind: u8, speed: u16, conf: u16, strs: [u8; 5]) -> Vec<u8> {
        let mut b = vec![0u8; 0x5C - 4];
        let put16 = |b: &mut Vec<u8>, off: usize, v: u16| b[off - 4..off - 2].copy_from_slice(&v.to_le_bytes());
        put16(&mut b, 0x04, array);
        put16(&mut b, 0x0C, size);
        b[0x1C - 4..0x20 - 4].copy_from_slice(&ext_size.to_le_bytes());
        b[0x0E - 4] = form;
        b[0x12 - 4] = kind;
        put16(&mut b, 0x15, speed);
        put16(&mut b, 0x20, conf);
        // Verweise: Locator 0x10, Bank 0x11, Hersteller 0x17, Serie 0x18, Teilenummer 0x1A
        b[0x10 - 4] = strs[0];
        b[0x11 - 4] = strs[1];
        b[0x17 - 4] = strs[2];
        b[0x18 - 4] = strs[3];
        b[0x1A - 4] = strs[4];
        b
    }

    pub fn sample_table() -> Vec<u8> {
        // Typ 0: Hersteller=1, Version=2, Datum=3 (Offsets 0x04, 0x05, 0x08)
        let mut t0 = vec![0u8; 0x14];
        t0[0] = 1;
        t0[1] = 2;
        t0[4] = 3;
        // Typ 1: Hersteller, Modell, Version, Serie (0x04–0x07), UUID (0x08..0x18), Wake (0x18), SKU 0x19, Familie 0x1A
        let mut t1 = vec![0u8; 0x1B - 4];
        t1[0] = 1;
        t1[1] = 2;
        t1[2] = 3;
        t1[3] = 4;
        t1[0x19 - 4] = 5;
        t1[0x1A - 4] = 6;
        // Typ 3: Hersteller=1, Typ=0x0A (Notebook) mit Schloss-Bit, Serie=2
        let t3 = vec![1u8, 0x8A, 0, 2, 0];
        let a16 = {
            let mut b = vec![0u8; 0x17 - 4];
            b[0x05 - 4] = 3; // Use = System Memory
            b
        };
        let cache16 = {
            let mut b = vec![0u8; 0x17 - 4];
            b[0x05 - 4] = 7; // Use = Cache
            b
        };
        raw(&[
            st(0, 0x0000, &t0, &["LENOVO", "R2AET35W (1.15 )", "03/14/2024"]),
            st(1, 0x0001, &t1, &["LENOVO", "21JK0047GE", "ThinkPad E14 Gen 5", "PF4K2M9X", "LENOVO_MT_21JK", "ThinkPad E14 Gen 5"]),
            st(2, 0x0002, &[1, 2, 0, 3], &["LENOVO", "21JK0047GE", "L1HF3AB0XYZ"]),
            st(3, 0x0003, &t3, &["LENOVO", "PF4K2M9X"]),
            st(16, 0x0010, &a16, &[]),
            st(16, 0x0011, &cache16, &[]),
            st(17, 0x0020, &mem17(0x0010, 8192, 0, 0x0D, 0x1A, 3200, 3200, [1, 2, 3, 4, 5]), &["DIMM A", "BANK 0", "Samsung", "12345678", "M471A1K43DB1-CWE"]),
            st(17, 0x0021, &mem17(0x0010, 0, 0, 0x0D, 0x02, 0, 0, [1, 2, 0, 0, 0]), &["DIMM B", "BANK 1"]),
            st(17, 0x0022, &mem17(0x0011, 512, 0, 0x0B, 0x02, 0, 0, [0, 0, 0, 0, 0]), &[]),
            st(127, 0x00FF, &[], &[]),
        ])
    }

    #[test]
    fn typen_0_1_2_3() {
        let t = parse_raw(&sample_table()).unwrap();
        assert_eq!((t.major, t.minor), (3, 4));
        let b = bios(&t);
        assert_eq!(b.vendor.as_deref(), Some("LENOVO"));
        assert_eq!(b.version.as_deref(), Some("R2AET35W (1.15 )"));
        assert_eq!(b.date.as_deref().and_then(bios_date_iso).as_deref(), Some("2024-03-14"));
        let s = system(&t);
        assert_eq!(s.manufacturer.as_deref(), Some("LENOVO"));
        assert_eq!(s.product.as_deref(), Some("21JK0047GE"));
        assert_eq!(s.version.as_deref(), Some("ThinkPad E14 Gen 5"));
        assert_eq!(s.serial.as_deref(), Some("PF4K2M9X"));
        assert_eq!(s.sku.as_deref(), Some("LENOVO_MT_21JK"));
        let mb = board(&t);
        assert_eq!(mb.manufacturer.as_deref(), Some("LENOVO"));
        assert_eq!(mb.product.as_deref(), Some("21JK0047GE"));
        assert_eq!(mb.version, None, "Verweis 0 = keine Zeichenkette");
        assert_eq!(mb.serial.as_deref(), Some("L1HF3AB0XYZ"));
        let c = chassis(&t);
        assert_eq!(c.kind, Some(10), "Schloss-Bit entfernt");
        assert_eq!(chassis_label(10), Some("Notebook"));
        assert!(chassis_is_portable(10));
        assert!(!chassis_is_portable(3));
        assert_eq!(chassis_label(35), Some("Mini-PC"));
        assert_eq!(chassis_label(2), None, "„Unknown“ = unbekannt");
    }

    #[test]
    fn typ_17_speicher() {
        let t = parse_raw(&sample_table()).unwrap();
        let m = memory_devices(&t);
        assert_eq!(m.len(), 2, "Riegel aus dem Cache-Array zählen nicht");
        assert_eq!(m[0].size_mb, Some(8192));
        assert_eq!(memory_type_label(m[0].mem_type), Some("DDR4"));
        assert_eq!(form_factor_label(m[0].form_factor), Some("SO-DIMM"));
        assert_eq!(m[0].speed, Some(3200));
        assert_eq!(m[0].configured_speed, Some(3200));
        assert_eq!(m[0].manufacturer.as_deref(), Some("Samsung"));
        assert_eq!(m[0].part_number.as_deref(), Some("M471A1K43DB1-CWE"));
        assert_eq!(m[0].locator.as_deref(), Some("DIMM A"));
        assert!(!is_soldered(&m[0]));
        assert_eq!(m[1].size_mb, Some(0), "leerer Steckplatz");
        assert_eq!(m[1].speed, None);
        assert_eq!(m[1].manufacturer, None);
    }

    #[test]
    fn speichergroessen_und_takte() {
        let s = |size: u16, ext: u32, speed: u16, conf: u16| Structure {
            kind: 17,
            handle: 1,
            data: [vec![17, 0x5C, 1, 0], mem17(0, size, ext, 0x09, 0x22, speed, conf, [0; 5])].concat(),
            strings: vec![],
        };
        assert_eq!(memory_size(&s(0x7FFF, 65536, 0, 0)), Some(65536), "erweitertes Feld ab 32 GB");
        assert_eq!(memory_size(&s(0x8000 | 2048, 0, 0, 0)), Some(2), "Bit 15 = KB");
        assert_eq!(memory_size(&s(0xFFFF, 0, 0, 0)), None, "unbekannt");
        let mut ext = s(16384, 0, 0xFFFF, 0xFFFF);
        ext.data[0x54..0x58].copy_from_slice(&8400u32.to_le_bytes());
        ext.data[0x58..0x5C].copy_from_slice(&6400u32.to_le_bytes());
        assert_eq!(memory_speed(&ext, 0x15, 0x54), Some(8400), "Takt im erweiterten Feld");
        assert_eq!(memory_speed(&ext, 0x20, 0x58), Some(6400));
        // Alte Firmware (SMBIOS 2.3): Struktur endet vor 0x20 → kein konfigurierter Takt
        let old = Structure { kind: 17, handle: 1, data: s(4096, 0, 1333, 0).data[..0x1B].to_vec(), strings: vec![] };
        assert_eq!(memory_size(&old), Some(4096));
        assert_eq!(memory_speed(&old, 0x15, 0x54), Some(1333));
        assert_eq!(memory_speed(&old, 0x20, 0x58), None);
    }

    #[test]
    fn verloeteter_speicher() {
        let base = MemoryDevice { mem_type: 0x1A, form_factor: 0x0D, ..Default::default() };
        assert!(!is_soldered(&base));
        assert!(is_soldered(&MemoryDevice { mem_type: 0x23, ..base.clone() }), "LPDDR5");
        assert!(is_soldered(&MemoryDevice { mem_type: 0x1E, ..base.clone() }), "LPDDR4");
        assert!(is_soldered(&MemoryDevice { form_factor: 0x0B, ..base.clone() }), "Row of chips");
        assert!(is_soldered(&MemoryDevice { locator: Some("ChannelA-DIMM0 Onboard".into()), ..base.clone() }));
        assert!(is_soldered(&MemoryDevice { bank: Some("ONBOARD MEMORY".into()), ..base }));
    }

    #[test]
    fn kaputte_tabellen_ohne_absturz() {
        let good = sample_table();
        // Jede abgeschnittene Länge muss ohne Panic gehen
        for cut in 0..good.len() {
            let _ = parse_raw(&good[..cut]).map(|t| {
                let _ = (bios(&t), system(&t), board(&t), chassis(&t), memory_devices(&t), processor(&t));
            });
        }
        assert!(parse_raw(&[1, 2, 3]).is_err());
        // Länge im Kopf grösser als die Daten
        let mut lie = good.clone();
        lie[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!parse_raw(&lie).unwrap().structures.is_empty());
        // Strukturlänge < 4 → Abbruch statt Endlosschleife
        assert!(parse_structures(&[1, 2, 0, 0, 0, 0]).is_empty());
        // Strukturlänge über das Ende hinaus
        assert!(parse_structures(&[1, 200, 0, 0, 1, 2, 3]).is_empty());
        // Verweis auf eine Zeichenkette, die es nicht gibt
        let t = parse_raw(&raw(&[st(1, 1, &[7, 9, 0, 0], &["nur eine"])])).unwrap();
        assert_eq!(system(&t).manufacturer, None);
        assert_eq!(system(&t).sku, None, "Feld ausserhalb der Struktur");
        // Doppel-Null fehlt am Ende: Struktur trotzdem lesbar
        let mut no_end = st(1, 1, &[1, 0, 0, 0], &["ASUS"]);
        no_end.truncate(no_end.len() - 1);
        let t = parse_raw(&raw(&[no_end])).unwrap();
        assert_eq!(system(&t).manufacturer.as_deref(), Some("ASUS"));
        // Zufallsdaten
        let mut seed = 12345u32;
        for _ in 0..200 {
            let junk: Vec<u8> = (0..300)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (seed >> 16) as u8
                })
                .collect();
            let t = Table { major: 3, minor: 0, structures: parse_structures(&junk) };
            let _ = (bios(&t), system(&t), board(&t), chassis(&t), memory_devices(&t), processor(&t));
        }
    }

    #[test]
    fn bios_datum() {
        assert_eq!(bios_date_iso("03/14/2024").as_deref(), Some("2024-03-14"));
        assert_eq!(bios_date_iso("12/31/99").as_deref(), Some("1999-12-31"));
        assert_eq!(bios_date_iso("01/02/23").as_deref(), Some("2023-01-02"));
        assert_eq!(bios_date_iso("2024-03-14"), None);
        assert_eq!(bios_date_iso("13/01/2024"), None);
        assert_eq!(bios_date_iso(""), None);
    }
}
