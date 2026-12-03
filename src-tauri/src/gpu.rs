//! Grafik-Sensoren für das Modul „Temps“ – nur lesen.
//!
//! * **NVIDIA:** NVML (`nvml.dll`), zur Laufzeit geladen – nur mit absolutem Pfad aus
//!   System32 bzw. `Program Files\NVIDIA Corporation\NVSMI`, nie über den Suchpfad. Keine
//!   Link-Abhängigkeit: Fehlt die DLL, ist das ein normaler Zustand. Temperatur, Lüfter (%),
//!   Takt, Auslastung, Leistungsaufnahme.
//! * **AMD, Intel Arc und alle anderen:** `D3DKMTQueryAdapterInfo` mit
//!   `KMTQAITYPE_ADAPTERPERFDATA` (gdi32, Teil von Windows) – dieselbe Quelle, aus der der
//!   Task-Manager „GPU-Temperatur“ zeigt. Herstellerneutral, ohne Treiber-DLL; liefert
//!   Temperatur und Lüfter-Drehzahl, sofern der Treiber sie meldet (WDDM 2.4+, meist nur
//!   dedizierte Grafikkarten). ADL/ADLX von AMD wird bewusst nicht benutzt (siehe PR).
//! * **Intel integriert:** hat ohne Zusatztreiber keinen eigenen Sensor – ehrlicher Hinweis.
//! * **Microsoft-Basistreiber:** keine Sensorwerte möglich.
//!
//! `GpuReader` bleibt für die Dauer der Temps-Sitzung offen; Drop entlädt NVML und schliesst
//! die Adapter-Handles.

use crate::temps::{self, SensorKind};
use crate::val::Val;

/// PCI-Hersteller-ID → Hersteller.
pub fn vendor_of(pci_vendor: u32) -> &'static str {
    match pci_vendor {
        0x10DE => "nvidia",
        0x1002 | 0x1022 => "amd",
        0x8086 => "intel",
        0x1414 => "microsoft",
        _ => "other",
    }
}

/// Milliwatt (NVML) → Watt, eine Nachkommastelle. 0 und Unsinn → None.
pub fn milliwatt_to_w(mw: u32) -> Option<f32> {
    (1..=2_000_000).contains(&mw).then(|| (mw as f32 / 100.0).round() / 10.0)
}

/// Temperatur einer GPU einordnen.
pub fn gpu_temp(c: Option<f32>) -> Val<temps::TempReading> {
    match c.and_then(|c| temps::reading(c, temps::limits_for(SensorKind::Gpu, None, None))) {
        Some(r) => Val::ok(r),
        None => Val::na("Der Grafiktreiber meldet keine Temperatur."),
    }
}

/// Bits von D3DKMT_ADAPTERTYPE (d3dkmthk.h): 2 = SoftwareDevice, 4 = HybridDiscrete,
/// 5 = HybridIntegrated, 6 = IndirectDisplayDevice.
pub const ADAPTER_SOFTWARE: u32 = 1 << 2;
pub const ADAPTER_HYBRID_INTEGRATED: u32 = 1 << 5;
pub const ADAPTER_INDIRECT: u32 = 1 << 6;

/// Adapter überspringen? Software-Renderer und indirekte Anzeigen (DisplayLink, Fernwartung)
/// haben keine eigenen Sensoren.
pub fn skip_adapter(type_bits: u32) -> bool {
    type_bits & (ADAPTER_SOFTWARE | ADAPTER_INDIRECT) != 0
}

/// Integrierte Grafik? Auf Hybrid-Notebooks sagt es Windows, sonst: Intel ohne Temperatur.
pub fn is_integrated(vendor: &str, type_bits: u32, has_temp: bool) -> bool {
    type_bits & ADAPTER_HYBRID_INTEGRATED != 0 || (vendor == "intel" && !has_temp)
}

/// Hinweis-Texte (nicht verfügbar) je nach Grafik.
pub const NA_INTEGRATED: &str = "Integrierte Grafik teilt sich den Sensor mit der CPU.";
pub const NA_BASIC: &str = "Kein Hersteller-Treiber installiert – mit dem Microsoft-Basistreiber sind keine Sensorwerte möglich.";
pub const NA_ONLY_NVML: &str = "Diesen Wert liest Sys-Conf nur bei NVIDIA-Grafik (NVML).";

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::temps::GpuBlock;
    use crate::winutil::{from_wide, wide};
    use std::ffi::c_void;
    use windows_sys::Wdk::Graphics::Direct3D::{
        D3DKMTCloseAdapter, D3DKMTEnumAdapters2, D3DKMTQueryAdapterInfo, D3DKMT_ADAPTERINFO, D3DKMT_ADAPTERREGISTRYINFO, D3DKMT_ADAPTERTYPE,
        D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_QUERYADAPTERINFO, D3DKMT_QUERY_DEVICE_IDS,
        KMTQAITYPE_ADAPTERPERFDATA, KMTQAITYPE_ADAPTERREGISTRYINFO, KMTQAITYPE_ADAPTERTYPE, KMTQAITYPE_PHYSICALADAPTERDEVICEIDS, KMTQUERYADAPTERINFOTYPE,
    };
    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32};

    // ---- NVML ---------------------------------------------------------------------------

    type Device = *mut c_void;
    type RawFn = unsafe extern "system" fn() -> isize;
    // Signaturen laut nvml.h (unter x64 gibt es nur eine Aufrufkonvention)
    type InitFn = unsafe extern "C" fn() -> i32;
    type CountFn = unsafe extern "C" fn(*mut u32) -> i32;
    type HandleFn = unsafe extern "C" fn(u32, *mut Device) -> i32;
    type NameFn = unsafe extern "C" fn(Device, *mut u8, u32) -> i32;
    type TempFn = unsafe extern "C" fn(Device, u32, *mut u32) -> i32;
    type U32Fn = unsafe extern "C" fn(Device, *mut u32) -> i32;
    type ClockFn = unsafe extern "C" fn(Device, u32, *mut u32) -> i32;
    type UtilFn = unsafe extern "C" fn(Device, *mut [u32; 2]) -> i32;

    const NVML_SUCCESS: i32 = 0;
    const NVML_TEMPERATURE_GPU: u32 = 0;
    const NVML_CLOCK_GRAPHICS: u32 = 0;

    struct Nvml {
        lib: HMODULE,
        shutdown: InitFn,
        devices: Vec<(String, Device)>,
        temp: Option<TempFn>,
        fan: Option<U32Fn>,
        clock: Option<ClockFn>,
        util: Option<UtilFn>,
        power: Option<U32Fn>,
    }

    impl Nvml {
        /// nvml.dll nur mit vollem Pfad laden (System32, sonst NVSMI-Ordner des Treibers).
        fn load() -> Option<Nvml> {
            let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            let pf = std::env::var("ProgramW6432").or_else(|_| std::env::var("ProgramFiles")).unwrap_or_else(|_| r"C:\Program Files".into());
            let candidates = [format!(r"{root}\System32\nvml.dll"), format!(r"{pf}\NVIDIA Corporation\NVSMI\nvml.dll")];
            let lib = candidates.iter().filter(|p| std::path::Path::new(p).is_file()).find_map(|p| {
                let w = wide(p);
                // SAFETY: absoluter Pfad; Abhängigkeiten nur aus dem DLL-Ordner und System32.
                let h = unsafe { LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) };
                (!h.is_null()).then_some(h)
            })?;
            let sym = |name: &std::ffi::CStr| -> Option<RawFn> {
                // SAFETY: lib ist geladen, name nullterminiert.
                unsafe { GetProcAddress(lib, name.as_ptr().cast()) }
            };
            // SAFETY (alle transmute): Funktionszeiger mit den Signaturen aus nvml.h.
            let init = sym(c"nvmlInit_v2").map(|f| unsafe { std::mem::transmute::<RawFn, InitFn>(f) });
            let shutdown = sym(c"nvmlShutdown").map(|f| unsafe { std::mem::transmute::<RawFn, InitFn>(f) });
            let count = sym(c"nvmlDeviceGetCount_v2").map(|f| unsafe { std::mem::transmute::<RawFn, CountFn>(f) });
            let handle = sym(c"nvmlDeviceGetHandleByIndex_v2").map(|f| unsafe { std::mem::transmute::<RawFn, HandleFn>(f) });
            let name = sym(c"nvmlDeviceGetName").map(|f| unsafe { std::mem::transmute::<RawFn, NameFn>(f) });
            let (Some(init), Some(shutdown), Some(count), Some(handle)) = (init, shutdown, count, handle) else {
                // SAFETY: lib stammt von LoadLibraryExW.
                unsafe { FreeLibrary(lib) };
                return None;
            };
            // SAFETY: Initialisierung laut Doku; bei Fehler DLL wieder entladen.
            if unsafe { init() } != NVML_SUCCESS {
                unsafe { FreeLibrary(lib) };
                return None;
            }
            let mut n = 0u32;
            // SAFETY: n wird beschrieben.
            if unsafe { count(&mut n) } != NVML_SUCCESS {
                n = 0;
            }
            let mut devices = Vec::new();
            for i in 0..n.min(8) {
                let mut d: Device = std::ptr::null_mut();
                // SAFETY: d wird beschrieben; Index < Anzahl.
                if unsafe { handle(i, &mut d) } != NVML_SUCCESS || d.is_null() {
                    continue;
                }
                let mut buf = [0u8; 96];
                let label = name
                    // SAFETY: buf hat 96 Byte Platz (NVML_DEVICE_NAME_V2_BUFFER_SIZE).
                    .filter(|f| unsafe { f(d, buf.as_mut_ptr(), buf.len() as u32) } == NVML_SUCCESS)
                    .map(|_| {
                        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                        String::from_utf8_lossy(&buf[..end]).trim().to_string()
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "NVIDIA-Grafik".into());
                devices.push((label, d));
            }
            Some(Nvml {
                lib,
                shutdown,
                devices,
                temp: sym(c"nvmlDeviceGetTemperature").map(|f| unsafe { std::mem::transmute::<RawFn, TempFn>(f) }),
                fan: sym(c"nvmlDeviceGetFanSpeed").map(|f| unsafe { std::mem::transmute::<RawFn, U32Fn>(f) }),
                clock: sym(c"nvmlDeviceGetClockInfo").map(|f| unsafe { std::mem::transmute::<RawFn, ClockFn>(f) }),
                util: sym(c"nvmlDeviceGetUtilizationRates").map(|f| unsafe { std::mem::transmute::<RawFn, UtilFn>(f) }),
                power: sym(c"nvmlDeviceGetPowerUsage").map(|f| unsafe { std::mem::transmute::<RawFn, U32Fn>(f) }),
            })
        }

        fn read(&self) -> Vec<GpuBlock> {
            const NA_DRIVER: &str = "Der NVIDIA-Treiber meldet diesen Wert nicht.";
            let u32_of = |f: Option<U32Fn>, d: Device| -> Option<u32> {
                let mut v = 0u32;
                // SAFETY: Funktion aus NVML, d ist ein gültiges Gerät, v wird beschrieben.
                f.filter(|f| unsafe { f(d, &mut v) } == NVML_SUCCESS).map(|_| v)
            };
            self.devices
                .iter()
                .map(|(name, d)| {
                    let d = *d;
                    let mut t = 0u32;
                    // SAFETY: wie oben.
                    let temp = self.temp.filter(|f| unsafe { f(d, NVML_TEMPERATURE_GPU, &mut t) } == NVML_SUCCESS).map(|_| t as f32);
                    let mut clk = 0u32;
                    // SAFETY: wie oben.
                    let clock = self.clock.filter(|f| unsafe { f(d, NVML_CLOCK_GRAPHICS, &mut clk) } == NVML_SUCCESS).map(|_| clk);
                    let mut util = [0u32; 2];
                    // SAFETY: nvmlUtilization_t = { gpu, memory } (zwei unsigned int).
                    let load = self.util.filter(|f| unsafe { f(d, &mut util) } == NVML_SUCCESS).map(|_| util[0].min(100));
                    let opt = |v: Option<u32>| v.map(Val::ok).unwrap_or_else(|| Val::na(NA_DRIVER));
                    GpuBlock {
                        name: name.clone(),
                        vendor: "nvidia",
                        source: "nvml",
                        integrated: false,
                        basic_driver: false,
                        temp: gpu_temp(temp),
                        fan_percent: u32_of(self.fan, d)
                            .filter(|&p| p <= 100)
                            .map(Val::ok)
                            .unwrap_or_else(|| Val::na("Kein Lüfter gemeldet (z. B. passiv gekühlt oder im Notebook über das Mainboard gesteuert).")),
                        fan_rpm: Val::na(NA_DRIVER),
                        clock_mhz: opt(clock.filter(|&c| (1..=10_000).contains(&c))),
                        load: opt(load),
                        power_w: u32_of(self.power, d).and_then(milliwatt_to_w).map(Val::ok).unwrap_or_else(|| Val::na(NA_DRIVER)),
                    }
                })
                .collect()
        }
    }

    impl Drop for Nvml {
        fn drop(&mut self) {
            // SAFETY: NVML beenden, dann die DLL entladen (genau einmal).
            unsafe {
                (self.shutdown)();
                FreeLibrary(self.lib);
            }
        }
    }

    // ---- D3DKMT (Windows-Grafikkern, wie der Task-Manager) --------------------------------

    struct Adapter {
        handle: u32,
        name: String,
        vendor: &'static str,
        type_bits: u32,
    }

    fn query<T>(handle: u32, kind: KMTQUERYADAPTERINFOTYPE, data: &mut T) -> bool {
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: handle, Type: kind, pPrivateDriverData: data as *mut T as *mut c_void, PrivateDriverDataSize: std::mem::size_of::<T>() as u32 };
        // SAFETY: data ist ein passendes, beschreibbares Struct der angegebenen Grösse.
        unsafe { D3DKMTQueryAdapterInfo(&mut q) >= 0 }
    }

    fn enum_adapters() -> Vec<Adapter> {
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 0, pAdapters: std::ptr::null_mut() };
        // SAFETY: erster Aufruf ohne Puffer fragt die Anzahl ab.
        if unsafe { D3DKMTEnumAdapters2(&mut e) } < 0 || e.NumAdapters == 0 {
            return Vec::new();
        }
        let mut infos = vec![D3DKMT_ADAPTERINFO::default(); e.NumAdapters.min(16) as usize];
        e.NumAdapters = infos.len() as u32;
        e.pAdapters = infos.as_mut_ptr();
        // SAFETY: Puffer für NumAdapters Einträge.
        if unsafe { D3DKMTEnumAdapters2(&mut e) } < 0 {
            return Vec::new();
        }
        infos.truncate(e.NumAdapters as usize);
        let mut out = Vec::new();
        for info in infos {
            let mut kind = D3DKMT_ADAPTERTYPE::default();
            // SAFETY: Union – der Wert ist als u32 lesbar.
            let type_bits = if query(info.hAdapter, KMTQAITYPE_ADAPTERTYPE, &mut kind) { unsafe { kind.Anonymous.Value } } else { 0 };
            let mut ids = D3DKMT_QUERY_DEVICE_IDS::default();
            let vendor = if query(info.hAdapter, KMTQAITYPE_PHYSICALADAPTERDEVICEIDS, &mut ids) { vendor_of(ids.DeviceIds.VendorID) } else { "other" };
            if skip_adapter(type_bits) || out.iter().any(|a: &Adapter| a.handle == info.hAdapter) {
                close(info.hAdapter);
                continue;
            }
            let mut reg = D3DKMT_ADAPTERREGISTRYINFO::default();
            let name = if query(info.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut reg) { from_wide(&reg.AdapterString).trim().to_string() } else { String::new() };
            let name = if name.is_empty() { "Grafikadapter".to_string() } else { name };
            out.push(Adapter { handle: info.hAdapter, name, vendor, type_bits });
        }
        out
    }

    /// Höchste WDDM-Version der echten Grafikadapter (z. B. 3100 = WDDM 3.1) – für die
    /// Windows-11-Bereitschaft (Checks). None = nicht abfragbar.
    pub fn wddm_version() -> Option<u32> {
        use windows_sys::Wdk::Graphics::Direct3D::KMTQAITYPE_DRIVERVERSION;
        let adapters = enum_adapters();
        let mut best: Option<u32> = None;
        for a in &adapters {
            let mut v: i32 = 0;
            if query(a.handle, KMTQAITYPE_DRIVERVERSION, &mut v) && v > 0 {
                best = Some(best.unwrap_or(0).max(v as u32));
            }
        }
        for a in adapters {
            close(a.handle);
        }
        best
    }

    fn close(handle: u32) {
        let c = D3DKMT_CLOSEADAPTER { hAdapter: handle };
        // SAFETY: Handle stammt von D3DKMTEnumAdapters2 und wird genau einmal geschlossen.
        unsafe { D3DKMTCloseAdapter(&c) };
    }

    fn read_adapter(a: &Adapter) -> GpuBlock {
        let basic = a.vendor == "microsoft";
        let mut perf = D3DKMT_ADAPTER_PERFDATA::default(); // PhysicalAdapterIndex = 0
        let have = !basic && query(a.handle, KMTQAITYPE_ADAPTERPERFDATA, &mut perf);
        let temp_c = if have { temps::deci_celsius_to_c(perf.Temperature) } else { None };
        let integrated = is_integrated(a.vendor, a.type_bits, temp_c.is_some());
        let temp = if basic {
            Val::na(NA_BASIC)
        } else if temp_c.is_none() && integrated {
            Val::na(NA_INTEGRATED)
        } else if temp_c.is_none() && a.vendor == "amd" {
            Val::na("Der AMD-Treiber meldet keine Temperatur. Bei integrierter Radeon-Grafik deckt die CPU-Temperatur den gemeinsamen Chip ab.")
        } else {
            gpu_temp(temp_c)
        };
        let fan_rpm = if have && (1..=20_000).contains(&perf.FanRPM) {
            Val::ok(perf.FanRPM)
        } else if basic {
            Val::na(NA_BASIC)
        } else {
            Val::na("Kein Lüfter gemeldet.")
        };
        // Generisch, weil die Werte verschiedene Typen haben (u32/f32)
        fn only<T>(basic: bool, v: &str) -> Val<T> {
            Val::na(if basic { NA_BASIC } else { v })
        }
        GpuBlock {
            name: a.name.clone(),
            vendor: a.vendor,
            source: if basic { "none" } else { "windows" },
            integrated,
            basic_driver: basic,
            temp,
            fan_percent: only(basic, NA_ONLY_NVML),
            fan_rpm,
            clock_mhz: only(basic, NA_ONLY_NVML),
            load: only(basic, NA_ONLY_NVML),
            power_w: only(basic, NA_ONLY_NVML),
        }
    }

    /// Bleibt für die Dauer der Sitzung offen (Adapter-Handles, NVML).
    pub struct GpuReader {
        nvml: Option<Nvml>,
        adapters: Vec<Adapter>,
    }

    // SAFETY: Die Handles/Zeiger gehören zu NVML bzw. dem Grafikkern; benutzt wird der Leser
    // nur unter dem Mutex der Sitzung, also nie gleichzeitig aus zwei Threads.
    unsafe impl Send for GpuReader {}

    impl GpuReader {
        pub fn open() -> GpuReader {
            let adapters = enum_adapters();
            // NVML nur laden, wenn es überhaupt eine NVIDIA-Grafik gibt
            let nvml = adapters.iter().any(|a| a.vendor == "nvidia").then(Nvml::load).flatten();
            GpuReader { nvml, adapters }
        }

        pub fn read(&mut self) -> Val<Vec<GpuBlock>> {
            let mut out = self.nvml.as_ref().map(Nvml::read).unwrap_or_default();
            let nvml_covers_nvidia = !out.is_empty();
            for a in &self.adapters {
                if a.vendor == "nvidia" && nvml_covers_nvidia {
                    continue; // NVML liefert mehr Werte
                }
                out.push(read_adapter(a));
            }
            if out.is_empty() {
                return Val::na("Windows meldet keinen Grafikadapter.");
            }
            Val::ok(out)
        }
    }

    impl Drop for GpuReader {
        fn drop(&mut self) {
            for a in &self.adapters {
                close(a.handle);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::temps::GpuBlock;
    use crate::val::Val;
    pub fn wddm_version() -> Option<u32> {
        None
    }
    pub struct GpuReader;
    impl GpuReader {
        pub fn open() -> GpuReader {
            GpuReader
        }
        pub fn read(&mut self) -> Val<Vec<GpuBlock>> {
            Val::na("Nur unter Windows verfügbar.")
        }
    }
}

pub use imp::{wddm_version, GpuReader};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hersteller() {
        assert_eq!(vendor_of(0x10DE), "nvidia");
        assert_eq!(vendor_of(0x1002), "amd");
        assert_eq!(vendor_of(0x8086), "intel");
        assert_eq!(vendor_of(0x1414), "microsoft");
        assert_eq!(vendor_of(0x5143), "other");
    }

    #[test]
    fn leistung_in_watt() {
        assert_eq!(milliwatt_to_w(35_250), Some(35.3));
        assert_eq!(milliwatt_to_w(0), None);
        assert_eq!(milliwatt_to_w(u32::MAX), None);
    }

    #[test]
    fn adapter_auswahl() {
        assert!(skip_adapter(ADAPTER_SOFTWARE), "Microsoft Basic Render Driver");
        assert!(skip_adapter(ADAPTER_INDIRECT | 0b11), "DisplayLink o. Ä.");
        assert!(!skip_adapter(0b11), "normale Grafik (Render + Display)");
        assert!(is_integrated("intel", 0, false), "Intel ohne Temperatur = integriert");
        assert!(!is_integrated("intel", 0, true), "Intel Arc mit Temperatur");
        assert!(is_integrated("amd", ADAPTER_HYBRID_INTEGRATED, false));
        assert!(!is_integrated("nvidia", 1 << 4, true));
    }

    #[test]
    fn gpu_temperatur() {
        let t = gpu_temp(Some(85.0));
        assert_eq!(t.value().unwrap().level, "warm");
        assert!(matches!(gpu_temp(None), Val::Na { .. }));
        assert!(matches!(gpu_temp(Some(400.0)), Val::Na { .. }));
    }
}
