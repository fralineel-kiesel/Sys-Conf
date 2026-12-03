//! CPU-Temperatur über PawnIO (Etappe 2, Stufe B) – **nur lesen, nur feste Register**.
//!
//! PawnIO führt signierte Module aus. Sys-Conf bettet zwei davon unverändert ein (aus dem
//! offiziellen Release `namazso/PawnIO.Modules` 0.2.12, LGPL-2.1, siehe
//! `pawnio-modules/README.md`): `IntelMSR.bin` und `AMDFamily17.bin`. Der Treiber prüft deren
//! Signatur selbst; Sys-Conf baut keine eigenen Module.
//!
//! Sicherheitsregel: Es gibt keine allgemeine „lies beliebiges Register“-Funktion. Gelesen wird
//! nur, was in `Register` steht (Adresse und Modul-Funktion fest im Code), und nie geschrieben.
//! Das Frontend kann nichts davon auswählen – es fragt nur „Temperatur bitte“.
//!
//! Formeln (wie Intel SDM Vol. 4 bzw. Linux `k10temp`, LibreHardwareMonitor):
//! * Intel: Temperatur = TjMax − Abstand. TjMax aus MSR 0x1A2 (Bits 23:16), Abstand aus
//!   0x1B1 (Paket, Bits 22:16) oder 0x19C (Kern), gültig nur mit Bit 31.
//! * AMD (Zen, Familie 17h–1Ah): SMN 0x00059800, (Wert >> 21) × 0.125 °C; −49 °C, wenn der
//!   Bereichs-Schalter gesetzt ist. Das ist „Tctl“ – bei einigen Modellen absichtlich höher.

use crate::temps::{limits_for, reading, SensorKind, TempReading};
use crate::val::Val;

/// Eingebettete, signierte Module (unverändert; Prüfsummen im Test unten).
pub const INTEL_MODULE: &[u8] = include_bytes!("../pawnio-modules/IntelMSR.bin");
pub const AMD_MODULE: &[u8] = include_bytes!("../pawnio-modules/AMDFamily17.bin");

/// Die EINZIGEN Register, die Sys-Conf je liest (Whitelist, bewusst privat).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Register {
    /// IA32_TEMPERATURE_TARGET – TjMax
    IntelTempTarget,
    /// IA32_PACKAGE_THERM_STATUS – Paket-Temperatur (Abstand zu TjMax)
    IntelPackageThermStatus,
    /// IA32_THERM_STATUS – Kern-Temperatur (Rückfall ohne Paket-Sensor)
    IntelThermStatus,
    /// THM_TCTL (SMN) – AMD Zen
    AmdThmTctl,
}

impl Register {
    /// (Modul-Funktion, Adresse)
    fn target(self) -> (&'static str, u64) {
        match self {
            Register::IntelTempTarget => ("ioctl_read_msr", 0x1A2),
            Register::IntelPackageThermStatus => ("ioctl_read_msr", 0x1B1),
            Register::IntelThermStatus => ("ioctl_read_msr", 0x19C),
            Register::AmdThmTctl => ("ioctl_read_smn", 0x0005_9800),
        }
    }
}

// ---------------------------------------------------------------------------
// Reine Logik (getestet)
// ---------------------------------------------------------------------------

/// TjMax, wenn die CPU 0x1A2 nicht (plausibel) meldet. Wird in der Oberfläche gekennzeichnet.
pub const TJMAX_FALLBACK: f32 = 100.0;

/// TjMax aus IA32_TEMPERATURE_TARGET (Bits 23:16). Unplausibel (nicht 50–130 °C) → None.
pub fn intel_tjmax(eax: u32) -> Option<f32> {
    let t = (eax >> 16) & 0xFF;
    (50..=130).contains(&t).then_some(t as f32)
}

/// Temperatur aus IA32_(PACKAGE_)THERM_STATUS. Ohne Gültig-Bit (31) → None.
pub fn intel_temp(status_eax: u32, tjmax: f32) -> Option<f32> {
    if status_eax & 0x8000_0000 == 0 {
        return None;
    }
    let delta = ((status_eax >> 16) & 0x7F) as f32;
    Some(tjmax - delta)
}

/// AMD THM_TCTL → °C. Bereichs-Schalter (Bit 19) oder „TJ_SEL“ = 11b (Bits 17:16) → −49 °C.
pub fn amd_tctl(reg: u32) -> f32 {
    let t = (reg >> 21) as f32 * 0.125;
    if reg & 0x8_0000 != 0 || reg & 0x3_0000 == 0x3_0000 {
        t - 49.0
    } else {
        t
    }
}

/// Bekannte Tctl-Versätze (Linux `k10temp`, Tabelle `tctl_offset_table`): Bei diesen Modellen
/// liegt Tctl absichtlich über der echten Temperatur (Lüftersteuerung).
const TCTL_OFFSETS: &[(&str, f32)] = &[
    ("AMD Ryzen 5 1600X", 20.0),
    ("AMD Ryzen 7 1700X", 20.0),
    ("AMD Ryzen 7 1800X", 20.0),
    ("AMD Ryzen 7 2700X", 10.0),
    ("AMD Ryzen Threadripper 19", 27.0),
    ("AMD Ryzen Threadripper 29", 27.0),
];

/// Versatz für diesen CPU-Namen (0 = keiner bekannt).
pub fn tctl_offset(cpu_name: &str) -> f32 {
    let name = cpu_name.split_whitespace().collect::<Vec<_>>().join(" ");
    TCTL_OFFSETS.iter().find(|(prefix, _)| name.starts_with(prefix)).map(|&(_, o)| o).unwrap_or(0.0)
}

/// Hersteller aus CPUID Leaf 0 (Register-Reihenfolge EBX, EDX, ECX).
pub fn cpuid_vendor(ebx: u32, edx: u32, ecx: u32) -> &'static str {
    let mut b = [0u8; 12];
    b[0..4].copy_from_slice(&ebx.to_le_bytes());
    b[4..8].copy_from_slice(&edx.to_le_bytes());
    b[8..12].copy_from_slice(&ecx.to_le_bytes());
    match &b {
        b"GenuineIntel" => "intel",
        b"AuthenticAMD" => "amd",
        _ => "other",
    }
}

/// Familie aus CPUID Leaf 1 EAX (Basis + erweiterte Familie bei 0xF).
pub fn cpuid_family(eax: u32) -> u32 {
    let base = (eax >> 8) & 0xF;
    if base == 0xF {
        base + ((eax >> 20) & 0xFF)
    } else {
        base
    }
}

/// Unterstützt AMDFamily17.bin diese Familie? (Modul: 17h–1Ah, sonst STATUS_NOT_SUPPORTED)
pub fn amd_family_supported(family: u32) -> bool {
    (0x17..=0x1A).contains(&family)
}

/// Intel-Thermalsensor laut CPUID Leaf 6 EAX: (Kern-Sensor DTS Bit 0, Paket-Sensor PTM Bit 6).
pub fn intel_sensors(leaf6_eax: u32) -> (bool, bool) {
    (leaf6_eax & 1 != 0, leaf6_eax & (1 << 6) != 0)
}

/// Eine Messung für den Kühlungs-Check (Etappe 3). Gelesen wird **dasselbe** Register wie
/// für die Temperatur (kein neuer Whitelist-Eintrag): bei Intel liefert IA32_(PACKAGE_)THERM_STATUS
/// in Bit 0 zusätzlich den aktuellen Drossel-Status („Thermal Status“, nur lesbar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoolingSample {
    pub temp: f32,
    /// nur Intel: Bit 0 gesetzt = die CPU drosselt gerade wegen Temperatur
    pub throttling: Option<bool>,
}

/// Bit 0 von IA32_(PACKAGE_)THERM_STATUS: aktueller thermischer Status (Intel SDM Vol. 4).
/// Bit 1 („Log“) wird bewusst ignoriert – es bleibt gesetzt, bis jemand es löscht.
pub fn intel_throttle_bit(status_eax: u32) -> bool {
    status_eax & 1 != 0
}

/// Ergebnis für die Prozessor-Karte.
#[derive(Debug, Clone, PartialEq)]
pub struct CpuTemp {
    pub temp: Val<TempReading>,
    pub label: Option<String>,
    pub note: Option<String>,
    /// true = PawnIO fehlt (Karte bietet die Installation an)
    pub needs_driver: bool,
}

impl CpuTemp {
    fn na(why: impl Into<String>) -> CpuTemp {
        CpuTemp { temp: Val::na(why), label: None, note: None, needs_driver: false }
    }
    fn of(value: f32, label: &str, note: Option<String>) -> CpuTemp {
        match reading(value, limits_for(SensorKind::Cpu, None, None)) {
            Some(r) => CpuTemp { temp: Val::ok(r), label: Some(label.into()), note, needs_driver: false },
            None => CpuTemp::na(format!("Unplausibler Messwert ({value:.0} °C).")),
        }
    }
}

pub const NO_DRIVER: &str = "Die CPU-Temperatur stellt Windows nicht von sich aus bereit.";
pub const NOT_SUPPORTED: &str = "CPU wird vom Modul nicht unterstützt.";

/// Windows-Fehler beim Laden/Ausführen → verständlicher Text.
pub fn module_error(code: u32, loading: bool) -> String {
    match code {
        50 => NOT_SUPPORTED.into(),                                                          // ERROR_NOT_SUPPORTED
        577 => "Windows hat die Signatur des PawnIO-Moduls nicht akzeptiert.".into(),       // ERROR_INVALID_IMAGE_HASH
        5 => "PawnIO hat den Zugriff verweigert.".into(),                                    // ERROR_ACCESS_DENIED
        _ if loading => format!("Das PawnIO-Modul liess sich nicht laden (Fehler {code})."),
        _ => format!("PawnIO konnte den Sensor nicht lesen (Fehler {code})."),
    }
}

// ---------------------------------------------------------------------------
// Windows: Modul laden, feste Register lesen
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::winutil::OwnedHandle;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows_sys::Win32::System::IO::DeviceIoControl;

    /// IOCTL-Codes aus PawnIO (`pawnio_um.h`): Gerätetyp 41394, METHOD_BUFFERED, FILE_ANY_ACCESS.
    const DEVICE_TYPE: u32 = 41394 << 16;
    const IOCTL_PIO_LOAD_BINARY: u32 = DEVICE_TYPE | (0x821 << 2);
    const IOCTL_PIO_EXECUTE_FN: u32 = DEVICE_TYPE | (0x841 << 2);
    /// Funktionsname im Execute-Aufruf: fest 32 Byte, mit Nullen aufgefüllt
    const FN_NAME_LENGTH: usize = 32;

    fn last_error() -> u32 {
        // SAFETY: liest nur den Fehlercode des Threads.
        unsafe { GetLastError() }
    }

    fn ioctl(h: &OwnedHandle, code: u32, input: &[u8], out: &mut [u8]) -> Result<usize, u32> {
        let mut got = 0u32;
        // SAFETY: Puffer mit den angegebenen Längen; synchron, ohne OVERLAPPED.
        let ok = unsafe {
            DeviceIoControl(h.0, code, input.as_ptr() as *const c_void, input.len() as u32, out.as_mut_ptr() as *mut c_void, out.len() as u32, &mut got, std::ptr::null_mut())
        };
        if ok == 0 {
            return Err(last_error());
        }
        Ok(got as usize)
    }

    /// Ein Gerät-Handle mit genau einem geladenen Modul (PawnIO: ein Modul pro Handle).
    struct Module(OwnedHandle);

    // SAFETY: Ein Datei-Handle darf von jedem Thread benutzt werden; Zugriffe laufen nur
    // nacheinander über den Mutex der Temps-Sitzung.
    unsafe impl Send for Module {}

    impl Module {
        fn load(blob: &[u8]) -> Result<Module, u32> {
            let h = crate::pawnio::open_device()?;
            ioctl(&h, IOCTL_PIO_LOAD_BINARY, blob, &mut [])?;
            Ok(Module(h))
        }

        /// Liest EIN Register aus der Whitelist. Ergebnis: untere 32 Bit (EAX bzw. SMN-Wert).
        fn read(&self, reg: Register) -> Result<u32, u32> {
            let (func, address) = reg.target();
            let mut input = [0u8; FN_NAME_LENGTH + 8];
            input[..func.len()].copy_from_slice(func.as_bytes());
            input[FN_NAME_LENGTH..].copy_from_slice(&address.to_le_bytes());
            let mut out = [0u8; 8];
            let n = ioctl(&self.0, IOCTL_PIO_EXECUTE_FN, &input, &mut out)?;
            if n < 8 {
                return Err(0x18); // ERROR_BAD_LENGTH
            }
            Ok(u64::from_le_bytes(out) as u32)
        }
    }

    #[cfg(target_arch = "x86_64")]
    fn cpuid(leaf: u32) -> [u32; 4] {
        // SAFETY: CPUID gibt es auf jeder x86_64-CPU. (Neuere Rust-Versionen brauchen kein
        // `unsafe` mehr, die Mindestversion 1.77 schon – darum die Ausnahme.)
        #[allow(unused_unsafe)]
        let r = unsafe { core::arch::x86_64::__cpuid_count(leaf, 0) };
        [r.eax, r.ebx, r.ecx, r.edx]
    }

    enum Kind {
        Intel { module: Module, tjmax: Option<f32>, package: bool },
        Amd { module: Module, offset: f32 },
    }

    /// Leser für eine Sitzung der Temps-Seite. Drop schliesst den Handle.
    pub struct Reader(Result<Kind, CpuTemp>);

    impl Reader {
        pub fn open(cpu_name: &str) -> Reader {
            Reader(open_kind(cpu_name))
        }

        /// Hersteller ("intel"/"amd") und TjMax (nur Intel, falls lesbar). None = nicht geöffnet.
        pub fn info(&self) -> Option<(&'static str, Option<f32>)> {
            match &self.0 {
                Ok(Kind::Intel { tjmax, .. }) => Some(("intel", *tjmax)),
                Ok(Kind::Amd { .. }) => Some(("amd", None)),
                Err(_) => None,
            }
        }

        /// Messung für den Kühlungs-Check: Temperatur (wie `read`) + Drossel-Bit bei Intel.
        pub fn sample(&self) -> Result<CoolingSample, CpuTemp> {
            match &self.0 {
                Ok(Kind::Intel { module, tjmax, package }) => {
                    let reg = if *package { Register::IntelPackageThermStatus } else { Register::IntelThermStatus };
                    let v = module.read(reg).map_err(|c| CpuTemp::na(module_error(c, false)))?;
                    let t = intel_temp(v, tjmax.unwrap_or(TJMAX_FALLBACK)).ok_or_else(|| CpuTemp::na("Der Sensor meldet gerade keinen gültigen Wert."))?;
                    Ok(CoolingSample { temp: t, throttling: Some(intel_throttle_bit(v)) })
                }
                _ => match self.read().temp {
                    Val::Ok { v } => Ok(CoolingSample { temp: v.value, throttling: None }),
                    _ => Err(self.read()),
                },
            }
        }

        pub fn read(&self) -> CpuTemp {
            match &self.0 {
                Err(e) => e.clone(),
                Ok(Kind::Intel { module, tjmax, package }) => {
                    let reg = if *package { Register::IntelPackageThermStatus } else { Register::IntelThermStatus };
                    let label = if *package { "CPU-Paket" } else { "Kern" };
                    let (tj, note) = match tjmax {
                        Some(t) => (*t, None),
                        None => (TJMAX_FALLBACK, Some("TjMax nicht lesbar – Sys-Conf rechnet mit 100 °C, der Wert kann einige Grad abweichen.".to_string())),
                    };
                    match module.read(reg) {
                        Ok(v) => match intel_temp(v, tj) {
                            Some(t) => CpuTemp::of(t, label, note),
                            None => CpuTemp::na("Der Sensor meldet gerade keinen gültigen Wert."),
                        },
                        Err(code) => CpuTemp::na(module_error(code, false)),
                    }
                }
                Ok(Kind::Amd { module, offset }) => match module.read(Register::AmdThmTctl) {
                    Ok(v) => {
                        let tctl = amd_tctl(v);
                        if *offset > 0.0 {
                            CpuTemp::of(tctl - offset, "Tdie", Some(format!("Aus Tctl berechnet: Dieses Modell meldet {offset:.0} °C mehr als die echte Temperatur.")))
                        } else {
                            CpuTemp::of(tctl, "Tctl", Some("AMD-Steuerwert (Tctl). Bei einigen Modellen liegt er absichtlich etwas über der echten Temperatur.".into()))
                        }
                    }
                    Err(code) => CpuTemp::na(module_error(code, false)),
                },
            }
        }
    }

    #[cfg(not(target_arch = "x86_64"))]
    fn open_kind(_cpu_name: &str) -> Result<Kind, CpuTemp> {
        Err(CpuTemp::na("Für diesen Prozessor gibt es kein passendes PawnIO-Modul."))
    }

    #[cfg(target_arch = "x86_64")]
    fn open_kind(cpu_name: &str) -> Result<Kind, CpuTemp> {
        let l0 = cpuid(0);
        let max_leaf = l0[0];
        let vendor = cpuid_vendor(l0[1], l0[3], l0[2]);
        if vendor == "other" {
            return Err(CpuTemp::na("Für diesen Prozessor gibt es kein passendes PawnIO-Modul."));
        }
        // Prüfen, was die CPU kann, BEVOR etwas geladen wird
        let mut intel_package = false;
        if vendor == "intel" {
            let (dts, ptm) = if max_leaf >= 6 { intel_sensors(cpuid(6)[0]) } else { (false, false) };
            if !dts {
                return Err(CpuTemp::na(NOT_SUPPORTED));
            }
            intel_package = ptm;
        } else if !amd_family_supported(cpuid_family(cpuid(1)[0])) {
            return Err(CpuTemp::na(NOT_SUPPORTED));
        }
        // Gerät öffnen + Modul laden
        let module = match Module::load(if vendor == "intel" { INTEL_MODULE } else { AMD_MODULE }) {
            Ok(m) => m,
            Err(ERROR_ACCESS_DENIED) => return Err(CpuTemp { temp: Val::Admin, label: None, note: None, needs_driver: false }),
            Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => {
                return Err(if crate::pawnio::installed_version().is_some() {
                    CpuTemp::na("PawnIO ist installiert, der Treiber läuft aber nicht. Oft hilft ein Neustart von Windows.")
                } else {
                    CpuTemp { temp: Val::na(NO_DRIVER), label: None, note: None, needs_driver: true }
                });
            }
            Err(code) => return Err(CpuTemp::na(module_error(code, true))),
        };
        Ok(if vendor == "intel" {
            let tjmax = module.read(Register::IntelTempTarget).ok().and_then(intel_tjmax);
            Kind::Intel { module, tjmax, package: intel_package }
        } else {
            Kind::Amd { module, offset: tctl_offset(cpu_name) }
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub struct Reader;
    impl Reader {
        pub fn open(_cpu_name: &str) -> Reader {
            Reader
        }
        pub fn read(&self) -> CpuTemp {
            CpuTemp { temp: Val::na(NO_DRIVER), label: None, note: None, needs_driver: true }
        }
        pub fn info(&self) -> Option<(&'static str, Option<f32>)> {
            None
        }
        pub fn sample(&self) -> Result<CoolingSample, CpuTemp> {
            Err(self.read())
        }
    }
}

pub use imp::Reader;

#[cfg(test)]
mod tests {
    use super::*;

    /// Prüfsummen der Dateien aus release_0_2_12.zip (siehe pawnio-modules/README.md)
    const INTEL_MODULE_SHA256: &str = "30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12";
    const AMD_MODULE_SHA256: &str = "dae74615761b78bdf064dfb3e136252ddcc6fc727d88f14738d0e5800d427a91";

    #[test]
    fn eingebettete_module_unveraendert() {
        assert_eq!(crate::sha256::hex(&crate::sha256::digest(INTEL_MODULE)), INTEL_MODULE_SHA256);
        assert_eq!(crate::sha256::hex(&crate::sha256::digest(AMD_MODULE)), AMD_MODULE_SHA256);
    }

    #[test]
    fn drossel_bit() {
        // Bit 0 = aktuell drosselnd, Bit 1 = Log (ignoriert), Bit 31 = gültig
        assert!(intel_throttle_bit(0x8000_0001));
        assert!(!intel_throttle_bit(0x8000_0002), "nur das Log-Bit zählt nicht");
        assert!(!intel_throttle_bit(0x884A_0000));
        assert_eq!(intel_temp(0x8814_0001, 100.0), Some(80.0), "Temperatur unabhängig vom Drossel-Bit");
    }

    #[test]
    fn whitelist_ist_fest() {
        // Nur Lese-Funktionen, nur diese Adressen – ein neuer Eintrag muss hier bewusst ergänzt werden
        let all = [Register::IntelTempTarget, Register::IntelPackageThermStatus, Register::IntelThermStatus, Register::AmdThmTctl];
        let targets: Vec<_> = all.iter().map(|r| r.target()).collect();
        assert_eq!(targets, vec![("ioctl_read_msr", 0x1A2), ("ioctl_read_msr", 0x1B1), ("ioctl_read_msr", 0x19C), ("ioctl_read_smn", 0x59800)]);
        assert!(targets.iter().all(|(f, _)| f.starts_with("ioctl_read_") && f.len() < 32));
    }

    #[test]
    fn intel_formeln() {
        // TjMax 100 °C (0x64 in Bits 23:16)
        assert_eq!(intel_tjmax(0x0064_0000), Some(100.0));
        assert_eq!(intel_tjmax(0x0F69_0A00), Some(105.0), "obere Bits (Offset) stören nicht");
        assert_eq!(intel_tjmax(0), None, "0 = nicht gemeldet → Rückfall");
        assert_eq!(intel_tjmax(0x00FF_0000), None, "255 ist unplausibel");
        // gültig, Abstand 35 → 65 °C
        assert_eq!(intel_temp(0x8000_0000 | (35 << 16), 100.0), Some(65.0));
        assert_eq!(intel_temp(35 << 16, 100.0), None, "ohne Gültig-Bit");
        // Bit 23 gehört nicht mehr zum Abstand (nur 22:16)
        assert_eq!(intel_temp(0x8080_0000 | (10 << 16), 100.0), Some(90.0));
    }

    #[test]
    fn amd_formeln() {
        // 50 °C = 400 × 0.125 → 400 << 21
        assert_eq!(amd_tctl(400 << 21), 50.0);
        assert_eq!(amd_tctl((800 << 21) | 0x8_0000), 51.0, "Bereichs-Schalter: −49");
        assert_eq!(amd_tctl((800 << 21) | 0x3_0000), 51.0, "TJ_SEL = 11b: −49");
        assert_eq!(amd_tctl((400 << 21) | 0x1_0000), 50.0, "TJ_SEL = 01b: kein Versatz");
        assert_eq!(amd_tctl(401 << 21), 50.125);
    }

    #[test]
    fn tctl_versatz() {
        assert_eq!(tctl_offset("AMD Ryzen 7 1700X Eight-Core Processor"), 20.0);
        assert_eq!(tctl_offset("AMD Ryzen 7 2700X Eight-Core Processor  "), 10.0);
        assert_eq!(tctl_offset("AMD Ryzen Threadripper 1950X 16-Core Processor"), 27.0);
        assert_eq!(tctl_offset("AMD  Ryzen 5 1600X"), 20.0, "doppelte Leerzeichen");
        assert_eq!(tctl_offset("AMD Ryzen 7 1700 Eight-Core Processor"), 0.0, "ohne X kein Versatz");
        assert_eq!(tctl_offset("AMD Ryzen 5 5600U with Radeon Graphics"), 0.0);
    }

    #[test]
    fn cpuid_auswerten() {
        // "GenuineIntel": EBX "Genu", EDX "ineI", ECX "ntel"
        let w = |s: &[u8; 4]| u32::from_le_bytes(*s);
        assert_eq!(cpuid_vendor(w(b"Genu"), w(b"ineI"), w(b"ntel")), "intel");
        assert_eq!(cpuid_vendor(w(b"Auth"), w(b"enti"), w(b"cAMD")), "amd");
        assert_eq!(cpuid_vendor(w(b"Hygo"), w(b"nGen"), w(b"uine")), "other");
        // Familie: Zen 2 (EAX 0x00870F10) = 0xF + 0x8 = 0x17; Zen 4 0x00A60F12 = 0x19; Intel 0x000906EA = 6
        assert_eq!(cpuid_family(0x0087_0F10), 0x17);
        assert_eq!(cpuid_family(0x00A6_0F12), 0x19);
        assert_eq!(cpuid_family(0x0009_06EA), 6);
        assert!(amd_family_supported(0x17) && amd_family_supported(0x1A));
        assert!(!amd_family_supported(0x15), "Bulldozer: anderes Modul");
        assert_eq!(intel_sensors(0b100_0001), (true, true));
        assert_eq!(intel_sensors(0b1), (true, false));
    }

    #[test]
    fn fehlertexte() {
        assert_eq!(module_error(50, true), NOT_SUPPORTED);
        assert!(module_error(1234, true).contains("1234"));
        assert!(module_error(1234, false).contains("lesen"));
    }

    #[test]
    fn messwert_einordnen() {
        let t = CpuTemp::of(85.0, "CPU-Paket", None);
        assert!(matches!(&t.temp, Val::Ok { v } if v.level == "warm"));
        assert_eq!(t.label.as_deref(), Some("CPU-Paket"));
        assert!(matches!(CpuTemp::of(400.0, "x", None).temp, Val::Na { .. }));
    }
}
