//! Leistungsindikatoren (PDH) und Prozessor-Grunddaten für das Modul „Temps“.
//!
//! **Wichtig – lokalisierte Zählernamen:** Auf deutschem Windows heisst das Objekt
//! „Prozessorinformationen“ statt „Processor Information“. Darum IMMER
//! `PdhAddEnglishCounterW` (englische Namen gelten auf jedem System), nie `PdhAddCounterW`.
//! Platzhalter `(*)` löst PDH beim Auslesen mit `PdhGetFormattedCounterArrayW` selbst auf
//! (eine Zeile pro Instanz). `PdhExpandWildCardPathW` arbeitet dagegen mit den
//! lokalisierten Namen – deshalb wird es hier nicht verwendet.
//!
//! * Takt: `\Processor Information(_Total)\Processor Frequency` (Basistakt, MHz) ×
//!   `% Processor Performance` / 100 – so rechnet der Task-Manager. Raten-Zähler: Der erste
//!   Wert entsteht erst bei der zweiten Messung (≈ 1 s).
//! * ACPI-Thermalzonen: `\Thermal Zone Information(*)\High Precision Temperature`
//!   (Zehntel-Kelvin), sonst `…\Temperature` (Kelvin). Braucht keine Adminrechte – anders als
//!   die WMI-Klasse `MSAcpi_ThermalZoneTemperature`, die hier bewusst nicht verwendet wird.
//! * Auslastung: `GetSystemTimes` (ohne PDH).

/// Hersteller aus dem CPUID-Text ("GenuineIntel", "AuthenticAMD").
pub fn vendor_from_id(id: &str) -> &'static str {
    match id.trim() {
        "GenuineIntel" => "intel",
        "AuthenticAMD" | "HygonGenuine" => "amd",
        _ => "other",
    }
}

#[cfg(windows)]
pub(crate) mod imp {
    use super::vendor_from_id;
    use crate::temps::{clock_mhz, deci_kelvin_to_c, kelvin_to_c, zone_label, CpuTimes, ZoneTemp};
    use crate::val::{self, Val};
    use crate::winreg::{read_string, Root};
    use crate::winutil::{from_wide_ptr, wide};
    use windows_sys::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
        PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
        PDH_MORE_DATA,
    };

    /// pdh.h: Werte über 100 % nicht abschneiden (Turbo-Takt liegt über 100 %).
    /// In windows-sys nicht enthalten, Wert laut pdh.h.
    const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
    const FMT: u32 = PDH_FMT_DOUBLE | PDH_FMT_NOCAP100;
    const CPU_KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";

    pub fn cpu_name() -> Val<String> {
        val::text(read_string(Root::LocalMachine, CPU_KEY, "ProcessorNameString").ok().flatten().as_deref(), "Windows nennt den Prozessor nicht.")
    }

    pub fn cpu_vendor() -> &'static str {
        read_string(Root::LocalMachine, CPU_KEY, "VendorIdentifier").ok().flatten().map(|v| vendor_from_id(&v)).unwrap_or("other")
    }

    pub fn system_times() -> Option<CpuTimes> {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;
        let mut t = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 3];
        // SAFETY: drei gültige Ausgabe-Strukturen.
        let ok = unsafe { GetSystemTimes(&mut t[0], &mut t[1], &mut t[2]) } != 0;
        let v = |f: &FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        ok.then(|| CpuTimes { idle: v(&t[0]), kernel: v(&t[1]), user: v(&t[2]) })
    }

    /// PDH-Abfrage, die sich selbst schliesst.
    struct Query(PDH_HQUERY);

    impl Query {
        fn open() -> Result<Query, String> {
            let mut h: PDH_HQUERY = std::ptr::null_mut();
            // SAFETY: Datenquelle null = Echtzeit; h wird beschrieben.
            let r = unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut h) };
            if r != 0 || h.is_null() {
                return Err(format!("Leistungsindikatoren nicht verfügbar (PDH-Fehler 0x{r:08X})."));
            }
            Ok(Query(h))
        }
        /// Zähler mit ENGLISCHEM Pfad hinzufügen. None = gibt es auf diesem System nicht.
        fn add(&self, path: &str) -> Option<PDH_HCOUNTER> {
            let p = wide(path);
            let mut c: PDH_HCOUNTER = std::ptr::null_mut();
            // SAFETY: Abfrage gültig, Pfad nullterminiert.
            let r = unsafe { PdhAddEnglishCounterW(self.0, p.as_ptr(), 0, &mut c) };
            (r == 0 && !c.is_null()).then_some(c)
        }
        fn collect(&self) -> bool {
            // SAFETY: Abfrage gültig.
            unsafe { PdhCollectQueryData(self.0) == 0 }
        }
    }

    impl Drop for Query {
        fn drop(&mut self) {
            // SAFETY: schliesst die Abfrage samt Zählern genau einmal.
            unsafe { PdhCloseQuery(self.0) };
        }
    }

    fn value(c: PDH_HCOUNTER) -> Option<f64> {
        // SAFETY: reines C-Struct; Zähler gehört zu einer offenen Abfrage.
        let mut v: PDH_FMT_COUNTERVALUE = unsafe { std::mem::zeroed() };
        let r = unsafe { PdhGetFormattedCounterValue(c, FMT, std::ptr::null_mut(), &mut v) };
        let ok = r == 0 && (v.CStatus == PDH_CSTATUS_VALID_DATA || v.CStatus == PDH_CSTATUS_NEW_DATA);
        // SAFETY: mit PDH_FMT_DOUBLE ist doubleValue das gültige Feld (v ist genullt, also immer lesbar).
        ok.then_some(unsafe { v.Anonymous.doubleValue }).filter(|d| d.is_finite())
    }

    /// Alle Instanzen eines Platzhalter-Zählers: (Instanzname, Wert).
    fn array(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
        let mut size = 0u32;
        let mut count = 0u32;
        // SAFETY: erster Aufruf ohne Puffer fragt die Grösse ab.
        let r = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, std::ptr::null_mut()) };
        if r != PDH_MORE_DATA || size == 0 || size > 1 << 20 {
            return Vec::new();
        }
        // Puffer als u64 anlegen → richtig ausgerichtet für die Strukturen
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        // SAFETY: buf ist mindestens `size` Bytes gross.
        let r = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, items) };
        if r != 0 {
            return Vec::new();
        }
        let max = (size as usize) / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        (0..(count as usize).min(max))
            .filter_map(|i| {
                // SAFETY: i liegt innerhalb der von PDH beschriebenen Einträge; die Namen zeigen in buf.
                let item = unsafe { std::ptr::read_unaligned(items.add(i)) };
                let ok = item.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA || item.FmtValue.CStatus == PDH_CSTATUS_NEW_DATA;
                if !ok {
                    return None;
                }
                // SAFETY: szName ist ein nullterminierter String in buf.
                let name = unsafe { from_wide_ptr(item.szName) };
                // SAFETY: PDH_FMT_DOUBLE → doubleValue.
                let v = unsafe { item.FmtValue.Anonymous.doubleValue };
                v.is_finite().then_some((name, v))
            })
            .collect()
    }

    /// Takt des Prozessors (Raten-Zähler, bleibt zwischen den Messrunden offen).
    pub struct CpuCounters {
        query: Query,
        base: PDH_HCOUNTER,
        perf: PDH_HCOUNTER,
    }

    // SAFETY: Die PDH-Handles sind nur Zeiger auf Daten von pdh.dll; benutzt werden sie nur
    // unter dem Mutex der Sitzung (nie gleichzeitig aus zwei Threads).
    unsafe impl Send for CpuCounters {}

    impl CpuCounters {
        pub fn open() -> Result<CpuCounters, String> {
            let query = Query::open()?;
            let base = query.add(r"\Processor Information(_Total)\Processor Frequency");
            let perf = query.add(r"\Processor Information(_Total)\% Processor Performance");
            let (Some(base), Some(perf)) = (base, perf) else {
                return Err("Windows stellt den Takt-Zähler nicht bereit.".into());
            };
            query.collect(); // erste Messung für den Raten-Zähler
            Ok(CpuCounters { query, base, perf })
        }

        pub fn clock_mhz(&self) -> Val<f32> {
            if !self.query.collect() {
                return Val::na("Der Takt-Zähler liefert keine Daten.");
            }
            match (value(self.base), value(self.perf)) {
                (Some(b), Some(p)) => clock_mhz(b, p).map(Val::ok).unwrap_or_else(|| Val::na("Erste Messung – der Wert erscheint nach etwa einer Sekunde.")),
                _ => Val::na("Erste Messung – der Wert erscheint nach etwa einer Sekunde."),
            }
        }
    }

    /// ACPI-Thermalzonen (alle Instanzen über den Platzhalter `(*)`).
    pub struct ZoneCounters {
        query: Query,
        precise: Option<PDH_HCOUNTER>,
        coarse: Option<PDH_HCOUNTER>,
    }

    // SAFETY: wie CpuCounters – nur unter dem Mutex der Sitzung benutzt.
    unsafe impl Send for ZoneCounters {}

    impl ZoneCounters {
        pub fn open() -> Result<ZoneCounters, String> {
            let query = Query::open()?;
            let precise = query.add(r"\Thermal Zone Information(*)\High Precision Temperature");
            let coarse = query.add(r"\Thermal Zone Information(*)\Temperature");
            if precise.is_none() && coarse.is_none() {
                return Err("Dieses Gerät meldet keine ACPI-Thermalzonen.".into());
            }
            Ok(ZoneCounters { query, precise, coarse })
        }

        pub fn read(&self) -> Val<Vec<ZoneTemp>> {
            if !self.query.collect() {
                return Val::na("Die Thermalzonen liefern keine Daten.");
            }
            // Bevorzugt Zehntel-Kelvin; Zonen ohne diesen Wert mit dem groben Kelvin-Wert ergänzen
            let mut out: Vec<ZoneTemp> = Vec::new();
            if let Some(c) = self.precise {
                for (name, v) in array(c) {
                    if let Some(t) = deci_kelvin_to_c(v) {
                        out.push(ZoneTemp { name: zone_label(&name), value: (t * 10.0).round() / 10.0 });
                    }
                }
            }
            if let Some(c) = self.coarse {
                for (name, v) in array(c) {
                    let label = zone_label(&name);
                    if out.iter().any(|z| z.name == label) {
                        continue;
                    }
                    if let Some(t) = kelvin_to_c(v) {
                        out.push(ZoneTemp { name: label, value: t.round() });
                    }
                }
            }
            out.sort_by(|a, b| a.name.cmp(&b.name));
            out.truncate(16);
            Val::ok(out)
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod imp {
    use crate::temps::{CpuTimes, ZoneTemp};
    use crate::val::Val;
    const ONLY: &str = "Nur unter Windows verfügbar.";
    pub fn cpu_name() -> Val<String> {
        Val::na(ONLY)
    }
    pub fn cpu_vendor() -> &'static str {
        "other"
    }
    pub fn system_times() -> Option<CpuTimes> {
        None
    }
    pub struct CpuCounters;
    impl CpuCounters {
        pub fn open() -> Result<CpuCounters, String> {
            Err(ONLY.into())
        }
        pub fn clock_mhz(&self) -> Val<f32> {
            Val::na(ONLY)
        }
    }
    pub struct ZoneCounters;
    impl ZoneCounters {
        pub fn open() -> Result<ZoneCounters, String> {
            Err(ONLY.into())
        }
        pub fn read(&self) -> Val<Vec<ZoneTemp>> {
            Val::na(ONLY)
        }
    }
}

pub use imp::{cpu_name, cpu_vendor, system_times, CpuCounters, ZoneCounters};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hersteller_aus_cpuid() {
        assert_eq!(vendor_from_id("GenuineIntel"), "intel");
        assert_eq!(vendor_from_id("AuthenticAMD"), "amd");
        assert_eq!(vendor_from_id(" AuthenticAMD "), "amd");
        assert_eq!(vendor_from_id("CentaurHauls"), "other");
        assert_eq!(vendor_from_id(""), "other");
    }
}
