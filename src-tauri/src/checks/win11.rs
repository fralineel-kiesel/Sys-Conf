//! Gruppe „Windows-11-Bereitschaft“: eigene Bewertung bereit / nicht bereit / unklar.
//!
//! Kriterien laut Microsoft („Windows 11 Systemanforderungen“): 64-Bit-CPU mit ≥ 1 GHz und
//! ≥ 2 Kernen · ≥ 4 GB RAM · ≥ 64 GB Speicher · UEFI und Secure-Boot-fähig (muss nicht an sein)
//! · TPM 2.0 · Grafik DirectX 12 mit WDDM 2.0 · CPU auf der Liste von Microsoft.
//!
//! Die CPU-Zuordnung ist **bewusst vorsichtig** (`cpu_support`): nur was sich eindeutig aus den
//! offiziellen Listen ableiten lässt („Windows 11, version 24H2 supported Intel/AMD processors“,
//! Stand 2025), wird „unterstützt“ oder „nicht unterstützt“. Alles andere ist „unklar“ mit dem
//! Hinweis, die Liste selbst zu prüfen (Pentium/Celeron/Atom, ältere mobile Ryzen, Xeon …).
//!
//! Status je Kriterium: erfüllt = gut, nicht erfüllt = Problem, unklar/nicht geprüft = nicht prüfbar.
//! Gesamturteil (`id = "win11-verdict"`): bereit = gut, nicht bereit = Problem, unklar = Hinweis.

use super::fmt::{self, GIB};
use super::{Finding, Status};

const G: &str = "win11";

/// Mindestens 4 GB RAM (mit Toleranz wie beim Arbeitsspeicher-Check).
pub const MIN_RAM_BYTES: u64 = 4 * GIB;
pub const RAM_TOLERANCE_BYTES: u64 = GIB / 2;
/// „64 GB“ Speicher: Hersteller zählen in 10⁹ Byte, ein 64-GB-eMMC meldet ~58 GiB.
pub const MIN_DISK_BYTES: u64 = 58 * GIB;
pub const MIN_CPU_MHZ: u32 = 1000;
pub const MIN_CPU_CORES: u32 = 2;
/// WDDM 2.0 (D3DKMT_DRIVERVERSION 2000)
pub const MIN_WDDM: u32 = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuSupport {
    Supported,
    NotSupported,
    Unclear,
}

/// Prozessorname vereinfachen: klein, ohne (R)/(TM)/®/™, Leerraum zusammengefasst.
pub fn normalize_cpu(name: &str) -> String {
    let s = name.to_lowercase().replace("(r)", " ").replace("(tm)", " ").replace(['®', '™'], " ");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Zahl am Anfang von `s` (Ziffern), dazu der Rest.
fn leading_digits(s: &str) -> (&str, &str) {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    (&s[..end], &s[end..])
}

/// Intel-Core-Generation aus der Modellnummer („8250u“ → 8, „1135g7“ → 11, „12700k“ → 12).
pub fn intel_generation(model: &str) -> Option<u32> {
    let (digits, _) = leading_digits(model);
    match digits.len() {
        // Core m: „7y30“ → 7
        1 => digits.parse().ok(),
        3 => Some(1),
        4 if digits.starts_with('1') => digits[..2].parse().ok(),
        4 => digits[..1].parse().ok(),
        5 => digits[..2].parse().ok(),
        _ => None,
    }
}

const WHY_LIST: &str = "Steht nicht eindeutig auf den Listen von Microsoft – bitte dort nachsehen (Suche: „Windows 11 supported processors“).";

/// CPU nach den offiziellen Listen einordnen – mit kurzem Grund.
pub fn cpu_support(name: &str) -> (CpuSupport, String) {
    use CpuSupport::*;
    let n = normalize_cpu(name);
    let tokens: Vec<&str> = n.split(' ').collect();
    // AMD zuerst prüfen: „Six-Core Processor“ enthält auch „core“
    let amd = n.contains("amd") || n.contains("ryzen") || n.contains("athlon");
    if !amd && (n.contains("intel") || n.contains("core") || n.contains("pentium") || n.contains("celeron") || n.contains("atom") || n.contains("xeon")) {
        if n.contains("core ultra") {
            return (Supported, "Intel Core Ultra steht auf der Liste.".into());
        }
        // Core i3/i5/i7/i9-xxxx und Core m3/m5/m7-xxxx
        for t in &tokens {
            if let Some((pre, model)) = t.split_once('-') {
                if matches!(pre, "i3" | "i5" | "i7" | "i9" | "m3" | "m5" | "m7") {
                    if model.starts_with('n') && pre == "i3" {
                        return (Supported, "Intel Core i3 der N-Serie steht auf der Liste.".into());
                    }
                    return match intel_generation(model) {
                        Some(g) if g >= 8 => (Supported, format!("Intel Core der {g}. Generation steht auf der Liste (ab 8. Generation).")),
                        Some(g) => (NotSupported, format!("Intel Core der {g}. Generation – Microsoft unterstützt erst ab der 8. Generation.")),
                        None => (Unclear, WHY_LIST.into()),
                    };
                }
            }
        }
        // Core 3/5/7/9 + dreistellige Nummer („Core 5 120U“, Series 1/2)
        if let Some(i) = tokens.iter().position(|t| *t == "core") {
            if let (Some(tier), Some(model)) = (tokens.get(i + 1), tokens.get(i + 2)) {
                if matches!(*tier, "3" | "5" | "7" | "9") && leading_digits(model).0.len() == 3 {
                    return (Supported, "Intel Core (Series 1/2) steht auf der Liste.".into());
                }
            }
        }
        // Intel Processor N100/N200
        if tokens.iter().any(|t| *t == "n100" || *t == "n200") {
            return (Supported, "Intel Processor N100/N200 steht auf der Liste.".into());
        }
        return (Unclear, WHY_LIST.into());
    }
    if amd {
        if n.contains("ryzen ai") || n.contains("ryzen z") {
            return (Unclear, WHY_LIST.into());
        }
        // Vor-Zen-Generationen (A-Serie, FX, Phenom, Sempron, Athlon II/64/X2/X4)
        let pre_zen = tokens.iter().any(|t| {
            ["a4-", "a6-", "a8-", "a9-", "a10-", "a12-", "fx-", "e1-", "e2-"].iter().any(|p| t.starts_with(p)) || matches!(*t, "fx" | "phenom" | "sempron" | "turion")
        }) || (n.contains("athlon") && tokens.iter().any(|t| matches!(*t, "ii" | "64" | "x2" | "x4")));
        if pre_zen {
            return (NotSupported, "AMD-Prozessor vor der Ryzen-Generation – nicht unterstützt.".into());
        }
        // vierstellige Modellnummer nach „ryzen“/„threadripper“ suchen
        let model = tokens.iter().find_map(|t| {
            let (d, rest) = leading_digits(t);
            (d.len() == 4).then(|| (d.to_string(), rest.to_string()))
        });
        if n.contains("threadripper") {
            return match model {
                Some((d, _)) if d.starts_with('1') || d.starts_with('2') => (NotSupported, "Threadripper der 1. und 2. Generation stehen nicht auf der Liste.".into()),
                _ => (Unclear, WHY_LIST.into()),
            };
        }
        if n.contains("ryzen") {
            let Some((d, suffix)) = model else { return (Unclear, WHY_LIST.into()) };
            let full = format!("{d}{suffix}");
            return match d.as_bytes()[0] {
                b'1' => (NotSupported, "Ryzen 1000 steht nicht auf der Liste.".into()),
                b'2' => {
                    if ["2600", "2700x", "2600x", "2500x", "2300x"].contains(&full.as_str()) {
                        (Supported, "Dieses Ryzen-2000-Modell steht auf der Liste.".into())
                    } else if suffix.starts_with('g') || suffix.starts_with('u') || suffix.starts_with('h') {
                        (NotSupported, "Ryzen 2000 mit Grafik (APU) steht nicht auf der Liste.".into())
                    } else {
                        (Unclear, WHY_LIST.into())
                    }
                }
                b'3' if full == "3300x" => (Unclear, WHY_LIST.into()),
                b'3'..=b'9' => (Supported, "Ryzen ab der 3000er-Serie steht auf der Liste.".into()),
                _ => (Unclear, WHY_LIST.into()),
            };
        }
        // Athlon (Zen): nur die ausdrücklich gelisteten Modelle
        if n.contains("athlon") {
            let listed = n.contains("3000g") || n.contains("300u") || n.contains("gold 3150") || n.contains("silver 3050");
            return if listed { (Supported, "Dieses Athlon-Modell steht auf der Liste.".into()) } else { (Unclear, WHY_LIST.into()) };
        }
        return (Unclear, WHY_LIST.into());
    }
    (Unclear, WHY_LIST.into())
}

/// Messwerte für die Bewertung (None = nicht lesbar).
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    pub cpu_name: Option<String>,
    pub cpu_cores: Option<u32>,
    pub cpu_mhz: Option<u32>,
    pub is_64bit: bool,
    pub ram_bytes: Option<u64>,
    pub disk_bytes: Option<u64>,
    /// Startmodus UEFI (false = Legacy-BIOS)
    pub uefi: Option<bool>,
    /// Firmware kennt Secure Boot (Schlüssel `UEFISecureBootEnabled` vorhanden)
    pub secure_boot_capable: Option<bool>,
    /// (vorhanden, Version)
    pub tpm: Option<(bool, String)>,
    /// D3DKMT_DRIVERVERSION, z. B. 3100
    pub wddm: Option<u32>,
    pub is_win11: bool,
}

fn crit(id: &str, title: &str, status: Status, value: impl Into<String>, explain: impl Into<String>) -> Finding {
    Finding::new(format!("win11-{id}"), G, title, status, value, explain)
}

fn met(ok: bool) -> Status {
    if ok {
        Status::Good
    } else {
        Status::Problem
    }
}

/// Alle Kriterien + Gesamturteil (letzter Eintrag).
pub fn evaluate(i: &Inputs) -> Vec<Finding> {
    let mut out = Vec::new();

    // Prozessor: 64 Bit, ≥ 1 GHz, ≥ 2 Kerne
    match (i.cpu_cores, i.cpu_mhz) {
        (Some(c), Some(m)) => {
            let ok = i.is_64bit && c >= MIN_CPU_CORES && m >= MIN_CPU_MHZ;
            out.push(crit("cpu", "Prozessor: 64 Bit, ≥ 1 GHz, ≥ 2 Kerne", met(ok), format!("{c} Kerne, {} GHz", fmt::num(f64::from(m) / 1000.0, 2)), if ok { "Erfüllt." } else { "Zu wenige Kerne oder zu langsam." }));
        }
        _ => out.push(Finding::unknown("win11-cpu", G, "Prozessor: 64 Bit, ≥ 1 GHz, ≥ 2 Kerne", "Kerne oder Takt sind nicht lesbar.")),
    }

    // Prozessor-Liste
    match &i.cpu_name {
        Some(name) => {
            let (s, why) = cpu_support(name);
            let (status, value) = match s {
                CpuSupport::Supported => (Status::Good, "unterstützt"),
                CpuSupport::NotSupported => (Status::Problem, "nicht unterstützt"),
                CpuSupport::Unclear => (Status::Unknown, "unklar"),
            };
            out.push(crit("cpulist", "Prozessor auf der Liste von Microsoft", status, value, format!("{name}: {why}")));
        }
        None => out.push(Finding::unknown("win11-cpulist", G, "Prozessor auf der Liste von Microsoft", "Der Prozessorname ist nicht lesbar.")),
    }

    // RAM
    match i.ram_bytes {
        Some(b) => out.push(crit("ram", "Arbeitsspeicher ≥ 4 GB", met(b + RAM_TOLERANCE_BYTES >= MIN_RAM_BYTES), fmt::bytes(b), "Windows 11 verlangt mindestens 4 GB.")),
        None => out.push(Finding::unknown("win11-ram", G, "Arbeitsspeicher ≥ 4 GB", "Die Grösse ist nicht lesbar.")),
    }

    // Speicher
    match i.disk_bytes {
        Some(b) => out.push(crit("disk", "Systemlaufwerk ≥ 64 GB", met(b >= MIN_DISK_BYTES), fmt::bytes(b), "Windows 11 verlangt ein Laufwerk mit mindestens 64 GB.")),
        None => out.push(Finding::unknown("win11-disk", G, "Systemlaufwerk ≥ 64 GB", "Die Grösse ist nicht lesbar.")),
    }

    // UEFI + Secure-Boot-fähig
    match (i.uefi, i.secure_boot_capable) {
        (Some(false), _) => out.push(
            crit("uefi", "UEFI mit Secure Boot", Status::Problem, "Legacy-BIOS", "Windows 11 braucht den UEFI-Startmodus. Umstellen geht im UEFI-Setup (Laufwerk muss GPT sein – vorher sichern).").step("Im UEFI-Setup CSM/Legacy ausschalten (Systemlaufwerk vorher mit mbr2gpt auf GPT umstellen lassen)."),
        ),
        (Some(true), Some(cap)) => out.push(crit("uefi", "UEFI mit Secure Boot", met(cap), if cap { "UEFI, Secure Boot möglich" } else { "UEFI ohne Secure Boot" }, "Secure Boot muss möglich sein, aber nicht eingeschaltet.")),
        _ => out.push(Finding::unknown("win11-uefi", G, "UEFI mit Secure Boot", "Der Startmodus ist nicht lesbar.")),
    }

    // TPM 2.0
    match &i.tpm {
        Some((true, v)) if v == "2.0" => out.push(crit("tpm", "TPM 2.0", Status::Good, "2.0", "Erfüllt.")),
        Some((true, v)) if v == "1.2" => out.push(crit("tpm", "TPM 2.0", Status::Problem, "1.2", "TPM 1.2 reicht nicht – vielleicht gibt es ein Firmware-Update auf 2.0.")),
        Some((false, _)) => out.push(
            crit("tpm", "TPM 2.0", Status::Problem, "nicht gefunden", "Oft ist das TPM nur im UEFI ausgeschaltet.")
                .step("Im UEFI-Setup das TPM einschalten: „Intel PTT“ (Intel) bzw. „fTPM“ (AMD).")
                .open("tpm"),
        ),
        _ => out.push(Finding::unknown("win11-tpm", G, "TPM 2.0", "Das TPM ist nicht abfragbar.")),
    }

    // Grafik: WDDM 2.0 (DirectX 12 selbst wird nicht einzeln geprüft)
    match i.wddm {
        Some(v) => {
            let ver = format!("WDDM {}.{}", v / 1000, (v % 1000) / 100);
            out.push(crit("gpu", "Grafik: DirectX 12 mit WDDM 2.0", met(v >= MIN_WDDM), ver, "Geprüft wird das Treibermodell (WDDM); DirectX 12 selbst wird nicht einzeln geprüft."));
        }
        None => out.push(Finding::new("win11-gpu", G, "Grafik: DirectX 12 mit WDDM 2.0", Status::Unknown, "nicht geprüft", "Das Treibermodell der Grafik ist nicht abfragbar.")),
    }

    // Gesamturteil – die Grafik „nicht geprüft“ allein macht das Urteil nicht unklar
    let not_met: Vec<&str> = out.iter().filter(|f| f.status == Status::Problem).map(|f| f.title.as_str()).collect();
    let unclear: Vec<&str> = out.iter().filter(|f| f.status == Status::Unknown && f.id != "win11-gpu").map(|f| f.title.as_str()).collect();
    let title = if i.is_win11 { "Hardware-Anforderungen von Windows 11" } else { "Windows-11-Bereitschaft" };
    let verdict = if !not_met.is_empty() {
        let mut f = Finding::new(
            "win11-verdict",
            G,
            title,
            Status::Problem,
            "nicht bereit",
            format!("Nicht erfüllt: {}.", not_met.join(", ")),
        );
        f.steps = out.iter().filter(|c| c.status == Status::Problem).flat_map(|c| c.steps.clone()).collect();
        f.steps.push("Ist ein Wechsel nicht möglich: Ersatz des Geräts planen (Windows 10 bekommt nur noch mit ESU Updates).".into());
        if out.iter().any(|c| c.id == "win11-tpm" && c.status == Status::Problem) {
            f = f.open("tpm");
        }
        f
    } else if !unclear.is_empty() {
        Finding::new("win11-verdict", G, title, Status::Hint, "unklar", format!("Alles andere ist erfüllt, aber nicht sicher prüfbar: {}.", unclear.join(", ")))
            .step("Prozessor in der Liste von Microsoft nachsehen (Suche: „Windows 11 supported processors“).")
            .step("Oder die App „PC-Integritätsprüfung“ von Microsoft verwenden.")
    } else {
        Finding::new("win11-verdict", G, title, Status::Good, "bereit", "Alle geprüften Anforderungen von Windows 11 sind erfüllt.")
    };
    out.push(verdict);
    out
}

// ---------------------------------------------------------------------------
// Sammeln
// ---------------------------------------------------------------------------

fn system_disk_size() -> Option<u64> {
    let vols = crate::storage::imp::volumes().ok()?;
    let sys = vols.iter().find(|v| v.system)?;
    if let Some(idx) = sys.disk_index {
        if let Some(size) = crate::storage::physical_disks().ok()?.iter().find(|d| d.index == idx).and_then(|d| d.size.value().copied()) {
            return Some(size);
        }
    }
    sys.size.value().copied()
}

pub fn readiness() -> Vec<Finding> {
    let cpu = crate::hwinfo::cpu();
    let mem = crate::hwinfo::memory();
    let (mode, legacy) = crate::sysinfo::imp::boot_mode();
    let uefi = mode.value().map(|_| !legacy);
    let sb = crate::sysinfo::imp::secure_boot(legacy);
    let tpm = crate::sysinfo::imp::tpm();
    let inputs = Inputs {
        cpu_name: cpu.name.value().cloned(),
        cpu_cores: cpu.cores.value().copied(),
        cpu_mhz: cpu.base_mhz.value().copied(),
        // Sys-Conf ist eine 64-Bit-Anwendung: läuft sie, sind Windows und CPU 64 Bit.
        is_64bit: cfg!(target_pointer_width = "64"),
        ram_bytes: mem.installed.value().copied().or(mem.usable.value().copied()),
        disk_bytes: system_disk_size(),
        uefi,
        secure_boot_capable: sb.value().map(|s| s != "unsupported"),
        tpm: tpm.value().map(|t| (t.present, t.version.clone())),
        wddm: crate::gpu::wddm_version(),
        is_win11: crate::winver::get_windows_version().is_win11,
    };
    evaluate(&inputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use CpuSupport::*;

    fn s(name: &str) -> CpuSupport {
        cpu_support(name).0
    }

    #[test]
    fn intel_zuordnung() {
        assert_eq!(s("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz"), Supported);
        assert_eq!(s("Intel(R) Core(TM) i7-7700HQ CPU @ 2.80GHz"), NotSupported);
        assert_eq!(s("Intel(R) Core(TM) i7-7820HQ CPU @ 2.90GHz"), NotSupported, "auf der 24H2-Liste nicht mehr");
        assert_eq!(s("Intel(R) Core(TM) i5-1135G7 @ 2.40GHz"), Supported);
        assert_eq!(s("11th Gen Intel(R) Core(TM) i5-1145G7 @ 2.60GHz"), Supported);
        assert_eq!(s("Intel(R) Core(TM) i7-1065G7 CPU @ 1.30GHz"), Supported);
        assert_eq!(s("12th Gen Intel(R) Core(TM) i5-1235U"), Supported);
        assert_eq!(s("13th Gen Intel(R) Core(TM) i9-13900K"), Supported);
        assert_eq!(s("Intel(R) Core(TM) i7-14700"), Supported);
        assert_eq!(s("Intel(R) Core(TM) i5-4590 CPU @ 3.30GHz"), NotSupported);
        assert_eq!(s("Intel(R) Core(TM) i7 CPU 920 @ 2.67GHz"), Unclear, "ohne Bindestrich lieber unklar");
        assert_eq!(s("Intel(R) Core(TM) i5 CPU M 520 @ 2.40GHz"), Unclear);
        assert_eq!(s("Intel(R) Core(TM) i3-N305"), Supported);
        assert_eq!(s("Intel(R) Core(TM) m3-8100Y CPU @ 1.10GHz"), Supported);
        assert_eq!(s("Intel(R) Core(TM) m3-7Y30 CPU @ 1.00GHz"), NotSupported);
        assert_eq!(s("Intel(R) Core(TM) Ultra 7 155H"), Supported);
        assert_eq!(s("Intel(R) Core(TM) 5 120U"), Supported);
        assert_eq!(s("Intel(R) N100"), Supported);
        assert_eq!(s("Intel(R) Processor N200"), Supported);
        assert_eq!(s("Intel(R) Processor N97"), Unclear);
        assert_eq!(s("Intel(R) Celeron(R) N4020 CPU @ 1.10GHz"), Unclear, "Celeron immer unklar");
        assert_eq!(s("Intel(R) Pentium(R) Silver N5030 CPU @ 1.10GHz"), Unclear);
        assert_eq!(s("Intel(R) Atom(TM) x5-Z8350 CPU @ 1.44GHz"), Unclear);
        assert_eq!(s("Intel(R) Xeon(R) CPU E3-1245 v5"), Unclear);
        assert_eq!(s("Intel(R) Core(TM) i5-L16G7"), Unclear, "Lakefield");
    }

    #[test]
    fn amd_zuordnung() {
        assert_eq!(s("AMD Ryzen 5 3500U with Radeon Vega Mobile Gfx"), Supported);
        assert_eq!(s("AMD Ryzen 5 PRO 4650U with Radeon Graphics"), Supported);
        assert_eq!(s("AMD Ryzen 7 5800H with Radeon Graphics"), Supported);
        assert_eq!(s("AMD Ryzen 5 7520U with Radeon Graphics"), Supported);
        assert_eq!(s("AMD Ryzen 5 2500U with Radeon Vega Mobile Gfx"), NotSupported);
        assert_eq!(s("AMD Ryzen 5 2400G with Radeon Vega Graphics"), NotSupported);
        assert_eq!(s("AMD Ryzen 5 2600 Six-Core Processor"), Supported);
        assert_eq!(s("AMD Ryzen 7 2700X Eight-Core Processor"), Supported);
        assert_eq!(s("AMD Ryzen 7 2700 Eight-Core Processor"), Unclear);
        assert_eq!(s("AMD Ryzen 5 1600 Six-Core Processor"), NotSupported);
        assert_eq!(s("AMD Ryzen 3 3300X 4-Core Processor"), Unclear);
        assert_eq!(s("AMD Ryzen AI 9 HX 370 w/ Radeon 890M"), Unclear);
        assert_eq!(s("AMD Ryzen Threadripper 1950X 16-Core Processor"), NotSupported);
        assert_eq!(s("AMD Ryzen Threadripper 3970X 32-Core Processor"), Unclear);
        assert_eq!(s("AMD Athlon Silver 3050U with Radeon Graphics"), Supported);
        assert_eq!(s("AMD Athlon 3000G with Radeon Vega Graphics"), Supported);
        assert_eq!(s("AMD Athlon 200GE with Radeon Vega Graphics"), Unclear);
        assert_eq!(s("AMD Athlon(tm) II X4 640 Processor"), NotSupported);
        assert_eq!(s("AMD A10-9600P RADEON R5, 10 COMPUTE CORES 4C+6G"), NotSupported);
        assert_eq!(s("AMD FX(tm)-8350 Eight-Core Processor"), NotSupported);
        assert_eq!(s("Snapdragon X Elite"), Unclear);
        assert_eq!(s(""), Unclear);
    }

    #[test]
    fn generationen() {
        assert_eq!(intel_generation("8250u"), Some(8));
        assert_eq!(intel_generation("1035g1"), Some(10));
        assert_eq!(intel_generation("10700k"), Some(10));
        assert_eq!(intel_generation("1335u"), Some(13));
        assert_eq!(intel_generation("520m"), Some(1));
        assert_eq!(intel_generation("x"), None);
    }

    fn good() -> Inputs {
        Inputs {
            cpu_name: Some("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz".into()),
            cpu_cores: Some(4),
            cpu_mhz: Some(1600),
            is_64bit: true,
            ram_bytes: Some(8 * GIB),
            disk_bytes: Some(238 * GIB),
            uefi: Some(true),
            secure_boot_capable: Some(true),
            tpm: Some((true, "2.0".into())),
            wddm: Some(3100),
            is_win11: false,
        }
    }

    fn verdict(i: &Inputs) -> Finding {
        evaluate(i).pop().unwrap()
    }

    #[test]
    fn urteil() {
        let v = verdict(&good());
        assert_eq!((v.status, v.value.as_str(), v.id.as_str()), (Status::Good, "bereit", "win11-verdict"));
        // CPU unklar + Rest ok → unklar
        let v = verdict(&Inputs { cpu_name: Some("Intel(R) Celeron(R) N4020".into()), ..good() });
        assert_eq!((v.status, v.value.as_str()), (Status::Hint, "unklar"));
        // TPM fehlt → nicht bereit, mit Tipp PTT/fTPM
        let v = verdict(&Inputs { tpm: Some((false, String::new())), ..good() });
        assert_eq!((v.status, v.value.as_str()), (Status::Problem, "nicht bereit"));
        assert!(v.steps.iter().any(|s| s.contains("PTT")));
        assert_eq!(v.open.as_deref(), Some("tpm"));
        // Legacy-BIOS
        assert_eq!(verdict(&Inputs { uefi: Some(false), ..good() }).status, Status::Problem);
        // Secure Boot nur möglich, nicht an: reicht
        assert_eq!(verdict(&Inputs { secure_boot_capable: Some(true), ..good() }).status, Status::Good);
        // Grafik nicht geprüft allein macht nicht unklar
        let all = evaluate(&Inputs { wddm: None, ..good() });
        assert_eq!(all.iter().find(|f| f.id == "win11-gpu").unwrap().value, "nicht geprüft");
        assert_eq!(all.last().unwrap().status, Status::Good);
        // WDDM 1.3 → nicht erfüllt
        assert_eq!(verdict(&Inputs { wddm: Some(1300), ..good() }).status, Status::Problem);
    }

    #[test]
    fn grenzen() {
        // RAM 4 GB (leicht darunter gemeldet) reicht, 3 GB nicht
        assert_eq!(verdict(&Inputs { ram_bytes: Some(4 * GIB - GIB / 4), ..good() }).status, Status::Good);
        assert_eq!(verdict(&Inputs { ram_bytes: Some(3 * GIB), ..good() }).status, Status::Problem);
        // 64-GB-eMMC (~58 GiB) reicht, 32 GB nicht
        assert_eq!(verdict(&Inputs { disk_bytes: Some(58 * GIB), ..good() }).status, Status::Good);
        assert_eq!(verdict(&Inputs { disk_bytes: Some(29 * GIB), ..good() }).status, Status::Problem);
        // 1 Kern / 900 MHz
        assert_eq!(verdict(&Inputs { cpu_cores: Some(1), ..good() }).status, Status::Problem);
        assert_eq!(verdict(&Inputs { cpu_mhz: Some(999), ..good() }).status, Status::Problem);
        assert_eq!(verdict(&Inputs { cpu_mhz: Some(1000), ..good() }).status, Status::Good);
        // Nichts lesbar → unklar, nie „bereit“
        let v = verdict(&Inputs { is_64bit: true, ..Inputs::default() });
        assert_eq!(v.status, Status::Hint);
        // Titel unter Windows 11
        assert!(verdict(&Inputs { is_win11: true, ..good() }).title.contains("Hardware-Anforderungen"));
    }
}
