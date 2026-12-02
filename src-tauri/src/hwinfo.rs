//! Modul Infos → Reiter „Hardware“: Prozessor, Arbeitsspeicher, Grafik, Bildschirme.
//! Nur lesen. Datenquellen (alle ohne Adminrechte):
//! * Prozessor: Registry `HARDWARE\DESCRIPTION\System\CentralProcessor\0` (Name, Hersteller,
//!   ~MHz), `GetLogicalProcessorInformationEx` (Kerne, Threads, P-/E-Kerne, Cache),
//!   `IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED)` + CPUID-Hypervisor-Bit
//! * Arbeitsspeicher: `GlobalMemoryStatusEx`, Riegel aus SMBIOS Typ 17
//! * Grafik: SetupAPI (nur vorhandene Geräte der Klasse „Display“) + Treiberschlüssel
//!   in der Registry (Version, Datum, Speicher)
//! * Bildschirme: `QueryDisplayConfig` (Name aus EDID), `EnumDisplaySettingsW`, `GetDpiForMonitor`

use crate::smbios;
use crate::val::{self, Val};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cpu {
    pub name: Val<String>,
    /// kurzer Name für Übersicht/Bericht, z. B. "Intel Core i5-1335U"
    pub short_name: Option<String>,
    /// "Intel" | "AMD" | Rohtext
    pub vendor: Val<String>,
    pub cores: Val<u32>,
    pub threads: Val<u32>,
    /// nur bei Hybrid-CPUs (P- und E-Kerne)
    pub p_cores: Option<u32>,
    pub e_cores: Option<u32>,
    pub base_mhz: Val<u32>,
    pub l2_kb: Val<u64>,
    pub l3_kb: Val<u64>,
    /// "on" | "off" | "hypervisor" (Hypervisor läuft, z. B. Hyper-V/VBS – also aktiviert)
    pub virtualization: Val<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MemModule {
    pub slot: String,
    /// MB, 0 = leer
    pub size_mb: u64,
    pub kind: Option<String>,
    pub form: Option<String>,
    pub speed: Option<u32>,
    pub configured_speed: Option<u32>,
    pub manufacturer: Val<String>,
    pub part_number: Val<String>,
    pub soldered: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    /// eingebaut laut Firmware (Bytes)
    pub installed: Val<u64>,
    /// für Windows nutzbar (Bytes)
    pub usable: Val<u64>,
    pub used: Val<u64>,
    pub available: Val<u64>,
    /// alle Steckplätze inkl. leerer
    pub modules: Val<Vec<MemModule>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub driver_version: Val<String>,
    /// "YYYY-MM-DD"
    pub driver_date: Val<String>,
    pub provider: Val<String>,
    /// eigener Grafikspeicher in Bytes
    pub memory: Val<u64>,
    /// integrierte Grafik (nutzt den Arbeitsspeicher mit)
    pub shared: bool,
    /// nur der Microsoft-Basistreiber läuft
    pub basic_driver: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    pub name: String,
    pub internal: bool,
    pub width: u32,
    pub height: u32,
    pub hz: Option<u32>,
    /// Prozent, z. B. 125
    pub scale: Option<u32>,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareInfo {
    pub cpu: Cpu,
    pub memory: Memory,
    pub gpus: Val<Vec<Gpu>>,
    pub displays: Val<Vec<Display>>,
}

// ---------------------------------------------------------------------------
// Reine Logik (getestet)
// ---------------------------------------------------------------------------

/// Prozessorname aufräumen: "13th Gen Intel(R) Core(TM) i7-13700H" → "Intel Core i7-13700H".
/// Entfernt (R)/(TM), „CPU“, „xxth Gen“, Takt („@ 2.40GHz“) und „with/w/ Radeon Graphics“.
pub fn cpu_short_name(raw: &str) -> String {
    let mut s = val::clean(raw);
    for junk in ["(R)", "(r)", "(TM)", "(tm)", "®", "™"] {
        s = s.replace(junk, "");
    }
    // Takt hinten abschneiden
    if let Some(at) = s.find(" @ ") {
        s.truncate(at);
    }
    let lower = s.to_lowercase();
    if let Some(w) = lower.find(" with ").or_else(|| lower.find(" w/ ")) {
        s.truncate(w);
    }
    let words: Vec<&str> = s
        .split_whitespace()
        .filter(|w| !w.eq_ignore_ascii_case("CPU") && !w.eq_ignore_ascii_case("Processor"))
        .collect();
    // "13th Gen" / "12th Gen" am Anfang weglassen
    let words: Vec<&str> = if words.len() > 2 && words[1].eq_ignore_ascii_case("Gen") && words[0].ends_with("th") {
        words[2..].to_vec()
    } else {
        words
    };
    words.join(" ")
}

/// Hersteller aus VendorIdentifier ("GenuineIntel"/"AuthenticAMD"), sonst aus dem Namen.
pub fn cpu_vendor(vendor_id: Option<&str>, name: &str) -> Option<String> {
    let id = vendor_id.unwrap_or("").trim();
    let n = name.to_lowercase();
    if id == "GenuineIntel" || n.contains("intel") {
        Some("Intel".into())
    } else if id == "AuthenticAMD" || n.contains("amd") || n.contains("ryzen") {
        Some("AMD".into())
    } else if !id.is_empty() {
        Some(id.to_string())
    } else {
        None
    }
}

/// Takt aus dem Namen ("… CPU @ 2.40GHz" → 2400). Neuere CPUs haben das nicht mehr.
pub fn mhz_from_name(name: &str) -> Option<u32> {
    let at = name.find('@')?;
    let rest = name[at + 1..].trim().to_lowercase();
    let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let v: f64 = num.parse().ok()?;
    if rest[num.len()..].trim_start().starts_with("ghz") && (0.3..10.0).contains(&v) {
        Some((v * 1000.0).round() as u32)
    } else {
        None
    }
}

/// P- und E-Kerne aus der „EfficiencyClass“ jedes Kerns. Höchste Klasse = P-Kerne.
/// Alle gleich → keine Hybrid-CPU → None.
pub fn core_split(classes: &[u8]) -> Option<(u32, u32)> {
    let max = *classes.iter().max()?;
    let min = *classes.iter().min()?;
    if max == min {
        return None;
    }
    let p = classes.iter().filter(|&&c| c == max).count() as u32;
    Some((p, classes.len() as u32 - p))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Topology {
    pub cores: u32,
    pub threads: u32,
    pub efficiency: Vec<u8>,
    pub l2_kb: u64,
    pub l3_kb: u64,
}

/// Puffer von GetLogicalProcessorInformationEx(RelationAll) auswerten.
/// Datensätze: Relationship (u32), Size (u32), dann je nach Art:
/// * Kern (0): Flags @8, EfficiencyClass @9, GroupCount @30, GROUP_AFFINITY[] ab @32 (je 16 Byte)
/// * Cache (2): Level @8, CacheSize (u32) @12
///
/// Jeder Zugriff wird geprüft – ein kaputter Puffer ergibt höchstens unvollständige Werte.
pub fn parse_topology(buf: &[u8]) -> Topology {
    let u16_at = |o: usize| buf.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| buf.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let u64_at = |o: usize| buf.get(o..o + 8).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]));
    let mut t = Topology::default();
    let mut pos = 0usize;
    let mut guard = 0;
    while let (Some(rel), Some(size)) = (u32_at(pos), u32_at(pos + 4)) {
        let size = size as usize;
        if size < 8 || pos + size > buf.len() || guard > 100_000 {
            break;
        }
        guard += 1;
        match rel {
            0 => {
                t.cores += 1;
                t.efficiency.push(buf.get(pos + 9).copied().unwrap_or(0));
                let groups = u16_at(pos + 30).unwrap_or(1).max(1) as usize;
                for g in 0..groups {
                    let off = pos + 32 + g * 16;
                    if off + 8 > pos + size {
                        break;
                    }
                    t.threads += u64_at(off).map(|m| m.count_ones()).unwrap_or(0);
                }
            }
            2 => {
                let level = buf.get(pos + 8).copied().unwrap_or(0);
                let kb = u64::from(u32_at(pos + 12).unwrap_or(0)) / 1024;
                match level {
                    2 => t.l2_kb += kb,
                    3 => t.l3_kb += kb,
                    _ => {}
                }
            }
            _ => {}
        }
        pos += size;
    }
    t
}

/// Integrierte Grafik (teilt sich den Arbeitsspeicher)? Erkennung über den Namen,
/// sonst über wenig eigenen Speicher (< 512 MB – das ist nur der reservierte Teil).
pub fn gpu_is_shared(name: &str, dedicated: Option<u64>) -> bool {
    let n = name.to_lowercase().replace("(r)", "").replace("(tm)", "");
    let n = val::clean(&n);
    if n.contains("microsoft basic display") {
        return true;
    }
    if n.contains("intel") {
        // Arc mit Modellnummer (A770, B580) = eigene Karte; „Intel Arc Graphics“ = integriert
        let discrete_arc = n.split_whitespace().any(|w| {
            let b = w.as_bytes();
            b.len() == 4 && (b[0] == b'a' || b[0] == b'b') && b[1..].iter().all(u8::is_ascii_digit)
        });
        if !discrete_arc {
            return true;
        }
    }
    if n.contains("amd") || n.contains("radeon") {
        // APUs: "AMD Radeon(TM) Graphics", "Radeon Vega 8 Graphics", "Radeon 780M Graphics"
        let apu = n.ends_with("radeon graphics")
            || (n.contains("vega") && n.contains("graphics"))
            || n.split_whitespace().any(|w| w.len() == 4 && w.ends_with('m') && w[..3].chars().all(|c| c.is_ascii_digit()));
        if apu {
            return true;
        }
    }
    matches!(dedicated, Some(b) if b < 512 * 1024 * 1024)
}

/// Treiberdatum aus der Registry ("4-19-2024" = Monat-Tag-Jahr) → "2024-04-19".
pub fn driver_date_iso(raw: &str) -> Option<String> {
    let p: Vec<&str> = raw.trim().split('-').collect();
    if p.len() != 3 {
        return None;
    }
    let (m, d, y): (u32, u32, u32) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (1990..=2100).contains(&y)).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Riegel aus SMBIOS → Anzeige-Daten.
pub fn modules_from(devs: &[smbios::MemoryDevice]) -> Vec<MemModule> {
    const MISSING: &str = "Die Firmware liefert diesen Wert nicht.";
    devs.iter()
        .enumerate()
        .map(|(i, d)| {
            let slot = [d.locator.as_deref(), d.bank.as_deref()]
                .iter()
                .flatten()
                .map(|s| val::clean(s))
                .find(|s| !val::is_placeholder(s))
                .unwrap_or_else(|| format!("Steckplatz {}", i + 1));
            let size_mb = d.size_mb.unwrap_or(0);
            MemModule {
                slot,
                size_mb,
                kind: smbios::memory_type_label(d.mem_type).map(str::to_string),
                form: smbios::form_factor_label(d.form_factor).map(str::to_string),
                speed: d.speed,
                configured_speed: d.configured_speed,
                manufacturer: if size_mb == 0 { Val::na("Steckplatz leer") } else { val::text(d.manufacturer.as_deref(), MISSING) },
                part_number: if size_mb == 0 { Val::na("Steckplatz leer") } else { val::text(d.part_number.as_deref(), MISSING) },
                soldered: size_mb > 0 && smbios::is_soldered(d),
            }
        })
        .collect()
}

fn cpu() -> Cpu {
    let raw = imp::cpu_registry();
    let name = raw.name.clone().map(|n| val::clean(&n)).filter(|n| !n.is_empty());
    let topo = imp::topology();
    let smbios_speed = smbios::cached().ok().and_then(|t| smbios::processor(t).current_speed);
    let base = name.as_deref().and_then(mhz_from_name).or(raw.mhz.filter(|&m| m > 0)).or(smbios_speed);
    let split = topo.as_ref().ok().and_then(|t| core_split(&t.efficiency));
    let topo_val = |f: fn(&Topology) -> u64| match &topo {
        Ok(t) if f(t) > 0 => Val::ok(f(t)),
        Ok(_) => Val::na("Windows meldet diesen Wert nicht."),
        Err(e) => Val::na(e.clone()),
    };
    Cpu {
        short_name: name.as_deref().map(cpu_short_name),
        vendor: cpu_vendor(raw.vendor_id.as_deref(), name.as_deref().unwrap_or(""))
            .map(Val::ok)
            .unwrap_or_else(|| Val::na("Unbekannt.")),
        name: name.map(Val::ok).unwrap_or_else(|| Val::na("Prozessorname nicht lesbar.")),
        cores: topo_val(|t| u64::from(t.cores)).map(|v| v as u32),
        threads: topo_val(|t| u64::from(t.threads)).map(|v| v as u32),
        p_cores: split.map(|s| s.0),
        e_cores: split.map(|s| s.1),
        base_mhz: base.map(Val::ok).unwrap_or_else(|| Val::na("Takt nicht lesbar.")),
        l2_kb: topo_val(|t| t.l2_kb),
        l3_kb: topo_val(|t| t.l3_kb),
        virtualization: imp::virtualization(),
    }
}

fn memory() -> Memory {
    let status = imp::memory_status();
    let modules: Val<Vec<MemModule>> = match smbios::cached() {
        Ok(t) => {
            let m = modules_from(&smbios::memory_devices(t));
            if m.is_empty() {
                Val::na("Die Firmware meldet keine Speicherriegel.")
            } else {
                Val::ok(m)
            }
        }
        Err(e) => Val::na(e),
    };
    // Eingebaut: Summe der Riegel, sonst GetPhysicallyInstalledSystemMemory
    let from_modules: u64 = modules.value().map(|m| m.iter().map(|x| x.size_mb).sum::<u64>()).unwrap_or(0);
    let installed = if from_modules > 0 { Val::ok(from_modules * 1024 * 1024) } else { imp::installed_memory() };
    let (usable, available) = match status {
        Ok((total, avail)) => (Val::ok(total), Val::ok(avail)),
        Err(e) => (Val::na(e.clone()), Val::na(e)),
    };
    let used = match (usable.value(), available.value()) {
        (Some(t), Some(a)) => Val::ok(t.saturating_sub(*a)),
        _ => Val::na("Nicht lesbar."),
    };
    Memory { installed, usable, used, available, modules }
}

pub fn read() -> HardwareInfo {
    HardwareInfo { cpu: cpu(), memory: memory(), gpus: imp::gpus().into(), displays: imp::displays().into() }
}

#[tauri::command]
pub async fn info_hardware() -> Result<HardwareInfo, String> {
    crate::blocking(|| Ok(read())).await
}

/// Nur Prozessor und Arbeitsspeicher – für die Übersicht (schneller als alles).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSummary {
    pub cpu: Cpu,
    pub memory: Memory,
}

#[tauri::command]
pub async fn info_hardware_summary() -> Result<HardwareSummary, String> {
    crate::blocking(|| Ok(HardwareSummary { cpu: cpu(), memory: memory() })).await
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

pub struct CpuRegistry {
    pub name: Option<String>,
    pub vendor_id: Option<String>,
    pub mhz: Option<u32>,
}

#[cfg(windows)]
mod imp {
    use super::{driver_date_iso, gpu_is_shared, parse_topology, CpuRegistry, Display, Gpu, Topology};
    use crate::val::{self, Val};
    use crate::winreg::{read_dword, read_string, RegKey, Root};
    use crate::winutil::{from_wide, wide};

    const CPU_KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";

    pub fn cpu_registry() -> CpuRegistry {
        CpuRegistry {
            name: read_string(Root::LocalMachine, CPU_KEY, "ProcessorNameString").ok().flatten(),
            vendor_id: read_string(Root::LocalMachine, CPU_KEY, "VendorIdentifier").ok().flatten(),
            mhz: read_dword(Root::LocalMachine, CPU_KEY, "~MHz").ok().flatten(),
        }
    }

    pub fn topology() -> Result<Topology, String> {
        use windows_sys::Win32::System::SystemInformation::{GetLogicalProcessorInformationEx, RelationAll};
        let mut len = 0u32;
        // SAFETY: erster Aufruf fragt nur die Grösse ab.
        unsafe { GetLogicalProcessorInformationEx(RelationAll, std::ptr::null_mut(), &mut len) };
        if len == 0 || len > 4 << 20 {
            return Err("Prozessor-Topologie nicht lesbar.".into());
        }
        let mut buf = vec![0u64; (len as usize).div_ceil(8)]; // 8-Byte-ausgerichtet
        // SAFETY: buf hat mindestens `len` Bytes.
        if unsafe { GetLogicalProcessorInformationEx(RelationAll, buf.as_mut_ptr().cast(), &mut len) } == 0 {
            return Err("Prozessor-Topologie nicht lesbar.".into());
        }
        // SAFETY: u64-Puffer als Bytes ansehen (gleiche Länge, nur lesend).
        let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const u8, (len as usize).min(buf.len() * 8)) };
        Ok(parse_topology(bytes))
    }

    pub fn virtualization() -> Val<String> {
        use windows_sys::Win32::System::Threading::{IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED};
        // SAFETY: einfacher Aufruf.
        if unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) } != 0 {
            return Val::ok("on".into());
        }
        // Läuft schon ein Hypervisor (Hyper-V, VBS, WSL2), sieht Windows die
        // Virtualisierung nicht mehr direkt – sie ist dann aber sicher eingeschaltet.
        #[cfg(target_arch = "x86_64")]
        {
            // CPUID Blatt 1, ECX Bit 31 = „Hypervisor vorhanden“
            #[allow(unused_unsafe)]
            // SAFETY: CPUID gibt es auf jeder x86_64-CPU.
            let ecx = unsafe { std::arch::x86_64::__cpuid(1) }.ecx;
            if ecx & (1 << 31) != 0 {
                return Val::ok("hypervisor".into());
            }
        }
        Val::ok("off".into())
    }

    /// (für Windows nutzbar, verfügbar) in Bytes
    pub fn memory_status() -> Result<(u64, u64), String> {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        // SAFETY: reines C-Struct, nullen ist gültig; dwLength muss gesetzt sein.
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        // SAFETY: m ist korrekt initialisiert.
        if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
            return Err("Speicherstatus nicht lesbar.".into());
        }
        Ok((m.ullTotalPhys, m.ullAvailPhys))
    }

    pub fn installed_memory() -> Val<u64> {
        use windows_sys::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory;
        let mut kb = 0u64;
        // SAFETY: kb wird beschrieben.
        if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0 && kb > 0 {
            Val::ok(kb * 1024)
        } else {
            Val::na("Die Firmware meldet den eingebauten Speicher nicht.")
        }
    }

    /// Zeichenketten-Eigenschaft eines Geräts aus der SetupAPI.
    unsafe fn device_property(
        set: windows_sys::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
        data: &windows_sys::Win32::Devices::DeviceAndDriverInstallation::SP_DEVINFO_DATA,
        prop: u32,
    ) -> Option<String> {
        use windows_sys::Win32::Devices::DeviceAndDriverInstallation::SetupDiGetDeviceRegistryPropertyW;
        let mut buf = [0u16; 512];
        let mut needed = 0u32;
        let ok = SetupDiGetDeviceRegistryPropertyW(
            set,
            data,
            prop,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            (buf.len() * 2) as u32,
            &mut needed,
        );
        (ok != 0).then(|| from_wide(&buf)).filter(|s| !s.is_empty())
    }

    pub fn gpus() -> Result<Vec<Gpu>, String> {
        use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
            SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, DIGCF_PRESENT, GUID_DEVCLASS_DISPLAY,
            SPDRP_DEVICEDESC, SPDRP_DRIVER, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
        };
        // SAFETY: nur vorhandene Geräte der Klasse „Display“; Liste wird unten freigegeben.
        let set = unsafe { SetupDiGetClassDevsW(&GUID_DEVCLASS_DISPLAY, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT) };
        if set == 0 || set == -1 {
            return Err("Grafikadapter nicht lesbar.".into());
        }
        struct Set(windows_sys::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO);
        impl Drop for Set {
            fn drop(&mut self) {
                // SAFETY: Liste stammt von SetupDiGetClassDevsW.
                unsafe { SetupDiDestroyDeviceInfoList(self.0) };
            }
        }
        let set = Set(set);
        let mut out = Vec::new();
        for i in 0..32u32 {
            // SAFETY: cbSize gesetzt, Rest genullt.
            let mut data: SP_DEVINFO_DATA = unsafe { std::mem::zeroed() };
            data.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            // SAFETY: data ist korrekt initialisiert.
            if unsafe { SetupDiEnumDeviceInfo(set.0, i, &mut data) } == 0 {
                break;
            }
            // SAFETY: set und data sind gültig.
            let name = unsafe { device_property(set.0, &data, SPDRP_FRIENDLYNAME).or_else(|| device_property(set.0, &data, SPDRP_DEVICEDESC)) }
                .unwrap_or_else(|| "Grafikadapter".into());
            // Treiberschlüssel, z. B. "{4d36e968-e325-11ce-bfc1-08002be10318}\0000"
            // SAFETY: wie oben.
            let driver_key = unsafe { device_property(set.0, &data, SPDRP_DRIVER) }.filter(|k| is_class_key(k));
            let key = driver_key.and_then(|k| RegKey::open(Root::LocalMachine, &format!(r"SYSTEM\CurrentControlSet\Control\Class\{k}")).ok());
            fn missing<T>() -> Val<T> {
                Val::na("Treiberdaten nicht lesbar.")
            }
            let (driver_version, driver_date, provider, memory) = match &key {
                Some(k) => (
                    k.string("DriverVersion").map(Val::ok).unwrap_or_else(missing),
                    k.string("DriverDate")
                        .map(|d| driver_date_iso(&d).map(Val::ok).unwrap_or(Val::Empty { raw: d }))
                        .unwrap_or_else(missing),
                    k.string("ProviderName").map(|p| val::text(Some(&p), "")).unwrap_or_else(missing),
                    k.number("HardwareInformation.qwMemorySize")
                        .or_else(|| k.number("HardwareInformation.MemorySize"))
                        .filter(|&b| b > 0)
                        .map(Val::ok)
                        .unwrap_or_else(|| Val::na("Der Treiber meldet keinen Grafikspeicher.")),
                ),
                None => (missing(), missing(), missing(), missing()),
            };
            let basic = name.to_lowercase().contains("microsoft basic display");
            out.push(Gpu {
                shared: gpu_is_shared(&name, memory.value().copied()),
                basic_driver: basic,
                name,
                driver_version,
                driver_date,
                provider,
                memory,
            });
        }
        Ok(out)
    }

    /// Nur Pfade der Form "{GUID}\0000" als Registry-Pfad verwenden.
    fn is_class_key(k: &str) -> bool {
        let b = k.as_bytes();
        b.len() == 43
            && b[0] == b'{'
            && b[37] == b'}'
            && b[38] == b'\\'
            && k[1..37].chars().all(|c| c.is_ascii_hexdigit() || c == '-')
            && k[39..].chars().all(|c| c.is_ascii_digit())
    }

    pub fn displays() -> Result<Vec<Display>, String> {
        use windows_sys::Win32::Devices::Display::{
            DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_PATH_INFO,
            DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
        };
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::Graphics::Gdi::{EnumDisplaySettingsW, MonitorFromPoint, DEVMODEW, ENUM_CURRENT_SETTINGS, MONITOR_DEFAULTTONEAREST};
        use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

        let (mut np, mut nm) = (0u32, 0u32);
        // SAFETY: fragt nur die nötigen Grössen ab.
        if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) } != 0 || np > 64 || nm > 128 {
            return Err("Bildschirme nicht lesbar.".into());
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        // SAFETY: Puffer haben die abgefragten Grössen.
        let r = unsafe { QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), std::ptr::null_mut()) };
        if r != 0 {
            return Err("Bildschirme nicht lesbar.".into());
        }
        paths.truncate(np as usize);
        let mut out = Vec::new();
        for p in &paths {
            // GDI-Name der Quelle ("\\.\DISPLAY1") – für Auflösung und Position
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            src.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            src.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            src.header.adapterId = p.sourceInfo.adapterId;
            src.header.id = p.sourceInfo.id;
            // SAFETY: Header beschreibt Typ und Grösse der Struktur korrekt.
            if unsafe { DisplayConfigGetDeviceInfo(&mut src.header) } != 0 {
                continue;
            }
            let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            tgt.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            tgt.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            tgt.header.adapterId = p.targetInfo.adapterId;
            tgt.header.id = p.targetInfo.id;
            // SAFETY: wie oben.
            let has_target = unsafe { DisplayConfigGetDeviceInfo(&mut tgt.header) } == 0;
            let tech = p.targetInfo.outputTechnology;
            let internal = matches!(
                tech,
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
            );
            let friendly = if has_target { from_wide(&tgt.monitorFriendlyDeviceName) } else { String::new() };
            let name = if !friendly.is_empty() {
                friendly
            } else if internal {
                "Integrierter Bildschirm".into()
            } else {
                "Bildschirm".into()
            };
            let rr = p.targetInfo.refreshRate;
            let mut hz = (rr.Denominator > 0).then(|| (f64::from(rr.Numerator) / f64::from(rr.Denominator)).round() as u32);

            let gdi = from_wide(&src.viewGdiDeviceName);
            let gdi_w = wide(&gdi);
            let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
            // SAFETY: dm.dmSize ist gesetzt; gdi_w nullterminiert.
            if unsafe { EnumDisplaySettingsW(gdi_w.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm) } == 0 {
                continue;
            }
            // SAFETY: Für Bildschirme gilt der Teil der Union mit dmPosition.
            let pos = unsafe { dm.Anonymous1.Anonymous2.dmPosition };
            if !matches!(hz, Some(h) if h > 0) && dm.dmDisplayFrequency > 1 {
                hz = Some(dm.dmDisplayFrequency);
            }
            // SAFETY: einfache Aufrufe; dpi wird beschrieben.
            let scale = unsafe {
                let mon = MonitorFromPoint(POINT { x: pos.x + 1, y: pos.y + 1 }, MONITOR_DEFAULTTONEAREST);
                let (mut dx, mut dy) = (0u32, 0u32);
                (!mon.is_null() && GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 && dx > 0).then(|| (dx * 100 + 48) / 96)
            };
            out.push(Display {
                name,
                internal,
                width: dm.dmPelsWidth,
                height: dm.dmPelsHeight,
                hz,
                scale,
                primary: pos.x == 0 && pos.y == 0,
            });
        }
        Ok(out)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{CpuRegistry, Display, Gpu, Topology};
    use crate::val::Val;
    const ONLY: &str = "Nur unter Windows verfügbar.";
    pub fn cpu_registry() -> CpuRegistry {
        CpuRegistry { name: None, vendor_id: None, mhz: None }
    }
    pub fn topology() -> Result<Topology, String> {
        Err(ONLY.into())
    }
    pub fn virtualization() -> Val<String> {
        Val::na(ONLY)
    }
    pub fn memory_status() -> Result<(u64, u64), String> {
        Err(ONLY.into())
    }
    pub fn installed_memory() -> Val<u64> {
        Val::na(ONLY)
    }
    pub fn gpus() -> Result<Vec<Gpu>, String> {
        Err(ONLY.into())
    }
    pub fn displays() -> Result<Vec<Display>, String> {
        Err(ONLY.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prozessornamen_intel_und_amd() {
        let cases = [
            ("13th Gen Intel(R) Core(TM) i7-13700H", "Intel Core i7-13700H", "Intel"),
            ("Intel(R) Core(TM) i5-1335U", "Intel Core i5-1335U", "Intel"),
            ("AMD Ryzen 5 5600U with Radeon Graphics", "AMD Ryzen 5 5600U", "AMD"),
            ("Intel(R) N100", "Intel N100", "Intel"),
            ("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz", "Intel Core i5-8250U", "Intel"),
            ("Intel(R) Celeron(R) J4125 CPU @ 2.00GHz", "Intel Celeron J4125", "Intel"),
            ("AMD Ryzen 7 PRO 7840U w/ Radeon 780M Graphics", "AMD Ryzen 7 PRO 7840U", "AMD"),
            ("  Intel(R)   Pentium(R) Silver N6000 @ 1.10GHz  ", "Intel Pentium Silver N6000", "Intel"),
        ];
        for (raw, short, vendor) in cases {
            assert_eq!(cpu_short_name(raw), short, "{raw}");
            assert_eq!(cpu_vendor(None, raw).as_deref(), Some(vendor), "{raw}");
        }
        assert_eq!(cpu_vendor(Some("AuthenticAMD"), "Unbekannt").as_deref(), Some("AMD"));
        assert_eq!(cpu_vendor(Some("GenuineIntel"), "").as_deref(), Some("Intel"));
        assert_eq!(cpu_vendor(None, "Qualcomm Snapdragon"), None);
    }

    #[test]
    fn takt_aus_dem_namen() {
        assert_eq!(mhz_from_name("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz"), Some(1600));
        assert_eq!(mhz_from_name("Intel(R) Celeron(R) J4125 CPU @ 2.00GHz"), Some(2000));
        assert_eq!(mhz_from_name("13th Gen Intel(R) Core(TM) i7-13700H"), None);
        assert_eq!(mhz_from_name("AMD Ryzen 5 5600U with Radeon Graphics"), None);
        assert_eq!(mhz_from_name("Kaputt @ viel GHz"), None);
    }

    #[test]
    fn hybrid_kerne() {
        // i7-13700H: 6 P-Kerne (Klasse 1), 8 E-Kerne (Klasse 0)
        let mut c = vec![1u8; 6];
        c.extend([0u8; 8]);
        assert_eq!(core_split(&c), Some((6, 8)));
        // i5-1335U: 2 P + 8 E
        let mut c = vec![1u8; 2];
        c.extend([0u8; 8]);
        assert_eq!(core_split(&c), Some((2, 8)));
        assert_eq!(core_split(&[0, 0, 0, 0]), None, "N100: nur E-Kerne → keine Hybrid-Anzeige");
        assert_eq!(core_split(&[0; 6]), None, "Ryzen 5 5600U: alle gleich");
        assert_eq!(core_split(&[]), None);
    }

    /// Datensatz „Kern“ bauen: EfficiencyClass und Thread-Maske.
    fn core_rec(eff: u8, mask: u64) -> Vec<u8> {
        let mut r = vec![0u8; 48];
        r[0..4].copy_from_slice(&0u32.to_le_bytes());
        r[4..8].copy_from_slice(&48u32.to_le_bytes());
        r[9] = eff;
        r[30..32].copy_from_slice(&1u16.to_le_bytes());
        r[32..40].copy_from_slice(&mask.to_le_bytes());
        r
    }

    fn cache_rec(level: u8, bytes: u32) -> Vec<u8> {
        let mut r = vec![0u8; 56];
        r[0..4].copy_from_slice(&2u32.to_le_bytes());
        r[4..8].copy_from_slice(&56u32.to_le_bytes());
        r[8] = level;
        r[12..16].copy_from_slice(&bytes.to_le_bytes());
        r
    }

    #[test]
    fn topologie_auswerten() {
        // 2 P-Kerne mit je 2 Threads, 2 E-Kerne mit je 1 Thread, 2× L2 à 1.25 MB, 1× L3 12 MB
        let buf = [
            core_rec(1, 0b11),
            core_rec(1, 0b1100),
            core_rec(0, 0b1_0000),
            core_rec(0, 0b10_0000),
            cache_rec(1, 48 * 1024),
            cache_rec(2, 1280 * 1024),
            cache_rec(2, 1280 * 1024),
            cache_rec(3, 12 * 1024 * 1024),
        ]
        .concat();
        let t = parse_topology(&buf);
        assert_eq!(t.cores, 4);
        assert_eq!(t.threads, 6);
        assert_eq!(core_split(&t.efficiency), Some((2, 2)));
        assert_eq!(t.l2_kb, 2560);
        assert_eq!(t.l3_kb, 12 * 1024);
        // Abgeschnitten oder Unsinn: kein Absturz
        for cut in 0..buf.len() {
            let _ = parse_topology(&buf[..cut]);
        }
        let mut bad = core_rec(0, 1);
        bad[4..8].copy_from_slice(&3u32.to_le_bytes()); // Grösse < 8
        assert_eq!(parse_topology(&bad).cores, 0);
    }

    #[test]
    fn integrierte_grafik() {
        let gb = 1024 * 1024 * 1024u64;
        assert!(gpu_is_shared("Intel(R) UHD Graphics", Some(128 << 20)));
        assert!(gpu_is_shared("Intel(R) Iris(R) Xe Graphics", Some(128 << 20)));
        assert!(gpu_is_shared("Intel(R) Graphics", None), "N100");
        assert!(gpu_is_shared("Intel(R) Arc(TM) Graphics", Some(128 << 20)), "Meteor Lake iGPU");
        assert!(!gpu_is_shared("Intel(R) Arc(TM) A770 Graphics", Some(16 * gb)), "Arc-Grafikkarte");
        assert!(gpu_is_shared("AMD Radeon(TM) Graphics", Some(512 << 20)), "APU mit 512 MB reserviert");
        assert!(gpu_is_shared("AMD Radeon(TM) Vega 8 Graphics", Some(gb)));
        assert!(gpu_is_shared("AMD Radeon 780M Graphics", Some(2 * gb)));
        assert!(!gpu_is_shared("AMD Radeon RX 6600", Some(8 * gb)));
        assert!(!gpu_is_shared("NVIDIA GeForce RTX 3050 Laptop GPU", Some(4 * gb)));
        assert!(!gpu_is_shared("NVIDIA T500", Some(2 * gb)));
        assert!(gpu_is_shared("Microsoft Basic Display Adapter", None));
        assert!(gpu_is_shared("Irgendein Adapter", Some(64 << 20)), "wenig eigener Speicher");
    }

    #[test]
    fn treiberdatum() {
        assert_eq!(driver_date_iso("4-19-2024").as_deref(), Some("2024-04-19"));
        assert_eq!(driver_date_iso("12-1-2023").as_deref(), Some("2023-12-01"));
        assert_eq!(driver_date_iso("2024-04-19"), None);
        assert_eq!(driver_date_iso("x"), None);
    }

    #[test]
    fn riegel_anzeigen() {
        let t = smbios::parse_raw(&smbios::tests::sample_table()).unwrap();
        let m = modules_from(&smbios::memory_devices(&t));
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].slot, "DIMM A");
        assert_eq!(m[0].kind.as_deref(), Some("DDR4"));
        assert_eq!(m[0].manufacturer, Val::ok("Samsung".to_string()));
        assert_eq!(m[1].size_mb, 0);
        assert_eq!(m[1].manufacturer, Val::na("Steckplatz leer"));
        assert!(!m[1].soldered, "leere Steckplätze sind nie verlötet");
    }
}
