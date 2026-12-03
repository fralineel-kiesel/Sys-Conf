//! Modul „Temps“ (Etappe 2): Temperaturen, Auslastung und Takt – **nur lesen**.
//!
//! * Pro Messrunde schickt das Frontend EINEN Befehl (`temps_read`) mit den Gruppen, die
//!   gerade fällig sind (Prozessor/Grafik 1 s, Laufwerke 5 s, weitere Sensoren 2 s). Das
//!   Backend liest alles auf einem Worker-Thread und gibt ein Ergebnis zurück – kein
//!   Dauer-Thread, kein Event-Strom.
//! * Zwischen zwei Runden merkt sich eine **Sitzung** (`Session`) offene Handles: PDH-Abfragen
//!   (Raten-Zähler brauchen zwei Messungen), die geladene NVML-DLL, Grafikadapter, die Liste
//!   der Laufwerke. `temps_release` gibt alles frei, sobald die Seite nicht mehr sichtbar ist.
//! * Einmal-Messungen (Übersicht, Bericht) benutzen eine offene Sitzung mit oder bauen eine
//!   kurze auf und räumen sie gleich wieder ab (`keep: false`).
//!
//! **Schwellen** (zentrale Quelle, Etappe 3 nutzt dieselben – gespiegelt in `src/tempsutil.ts`,
//! ein Test vergleicht beide Dateien):
//!
//! | Sensor   | normal   | warm     | heiss  |
//! |----------|----------|----------|--------|
//! | CPU/GPU  | < 80 °C  | 80–89 °C | ≥ 90 °C |
//! | NVMe/SSD | < 65 °C  | 65–74 °C | ≥ 75 °C |
//! | HDD      | < 45 °C  | 45–54 °C | ≥ 55 °C |
//!
//! Meldet ein Laufwerk eigene, plausible Schwellen (Warning/Critical), haben diese Vorrang.

use crate::val::Val;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Schwellen und Einordnung (rein, getestet)
// ---------------------------------------------------------------------------

/// Ab hier „warm“ bzw. „heiss“ (°C).
pub const CPU_WARM_C: f32 = 80.0;
pub const CPU_HOT_C: f32 = 90.0;
pub const GPU_WARM_C: f32 = 80.0;
pub const GPU_HOT_C: f32 = 90.0;
pub const SSD_WARM_C: f32 = 65.0;
pub const SSD_HOT_C: f32 = 75.0;
pub const HDD_WARM_C: f32 = 45.0;
pub const HDD_HOT_C: f32 = 55.0;

/// Vom Laufwerk gemeldete Schwellen gelten nur in diesem Bereich (sonst Unsinn/Platzhalter).
pub const DEVICE_LIMIT_MIN_C: f32 = 40.0;
pub const DEVICE_LIMIT_MAX_C: f32 = 120.0;

/// Werte ausserhalb gelten als Messfehler („nicht verfügbar“).
pub const PLAUSIBLE_MIN_C: f32 = -40.0;
pub const PLAUSIBLE_MAX_C: f32 = 150.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensorKind {
    Cpu,
    Gpu,
    Ssd,
    Hdd,
}

impl SensorKind {
    /// Laufwerkstyp aus `storage::disk_kind` → Schwellen-Art (alles ausser HDD gilt als SSD).
    pub fn for_disk(kind: &str) -> SensorKind {
        if kind == "hdd" {
            SensorKind::Hdd
        } else {
            SensorKind::Ssd
        }
    }

    fn defaults(self) -> (f32, f32) {
        match self {
            SensorKind::Cpu => (CPU_WARM_C, CPU_HOT_C),
            SensorKind::Gpu => (GPU_WARM_C, GPU_HOT_C),
            SensorKind::Ssd => (SSD_WARM_C, SSD_HOT_C),
            SensorKind::Hdd => (HDD_WARM_C, HDD_HOT_C),
        }
    }
}

/// Grenzen, nach denen ein Wert eingeordnet wird.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub warm: f32,
    pub hot: f32,
    /// "device" = vom Laufwerk gemeldet, "default" = Standardschwellen von Sys-Conf
    pub source: &'static str,
}

/// Schwellen wählen: Gerät meldet plausible Warn-/Kritisch-Werte → diese, sonst Standard.
/// Plausibel heisst: beide im Bereich 40–120 °C und Warnung < Kritisch.
/// (0 = „meldet keine“ fällt so automatisch durch.)
pub fn limits_for(kind: SensorKind, device_warn: Option<f32>, device_crit: Option<f32>) -> Limits {
    let plausible = |v: f32| (DEVICE_LIMIT_MIN_C..=DEVICE_LIMIT_MAX_C).contains(&v);
    if let (Some(w), Some(c)) = (device_warn, device_crit) {
        if plausible(w) && plausible(c) && w < c {
            return Limits { warm: w, hot: c, source: "device" };
        }
    }
    let (warm, hot) = kind.defaults();
    Limits { warm, hot, source: "default" }
}

/// "ok" (normal) | "warm" | "hot" (heiss). Verglichen wird der gerundete Wert – so passt
/// die Farbe immer zur angezeigten ganzen Zahl (79,6 °C → „80 °C“ → warm).
pub fn level(value: f32, limits: &Limits) -> &'static str {
    let v = value.round();
    if v >= limits.hot {
        "hot"
    } else if v >= limits.warm {
        "warm"
    } else {
        "ok"
    }
}

/// Eine Temperatur mit Einordnung, so wie das Frontend sie zeigt.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempReading {
    /// °C, eine Nachkommastelle (angezeigt wird gerundet)
    pub value: f32,
    pub limits: Limits,
    /// "ok" | "warm" | "hot"
    pub level: &'static str,
}

/// Wert prüfen und einordnen. Unplausibel → None (wird „nicht verfügbar“).
pub fn reading(value: f32, limits: Limits) -> Option<TempReading> {
    if !value.is_finite() || !(PLAUSIBLE_MIN_C..=PLAUSIBLE_MAX_C).contains(&value) {
        return None;
    }
    let value = (value * 10.0).round() / 10.0;
    Some(TempReading { value, level: level(value, &limits), limits })
}

// ---------------------------------------------------------------------------
// Umrechnungen (rein, getestet)
// ---------------------------------------------------------------------------

/// Zehntel-Kelvin → °C (PDH „High Precision Temperature“). 0 = kein Wert.
pub fn deci_kelvin_to_c(dk: f64) -> Option<f32> {
    if !dk.is_finite() || dk <= 0.0 {
        return None;
    }
    plausible(dk / 10.0 - 273.15)
}

/// Kelvin → °C (PDH „Temperature“ der Thermalzonen). 0 = kein Wert.
pub fn kelvin_to_c(k: f64) -> Option<f32> {
    if !k.is_finite() || k <= 0.0 {
        return None;
    }
    plausible(k - 273.15)
}

/// Zehntel-°C → °C (D3DKMT_ADAPTER_PERFDATA.Temperature). 0 = Treiber meldet nichts.
pub fn deci_celsius_to_c(dc: u32) -> Option<f32> {
    if dc == 0 {
        return None;
    }
    plausible(f64::from(dc) / 10.0)
}

fn plausible(c: f64) -> Option<f32> {
    let c = c as f32;
    (c.is_finite() && (PLAUSIBLE_MIN_C..=PLAUSIBLE_MAX_C).contains(&c)).then_some(c)
}

/// Takt wie im Task-Manager: Basistakt („Processor Frequency“, MHz) × „% Processor Performance“.
/// Der Prozentwert liegt mit Turbo über 100 – darum ohne Kappung bei 100 lesen.
pub fn clock_mhz(base_mhz: f64, perf_percent: f64) -> Option<f32> {
    if !(100.0..=10_000.0).contains(&base_mhz) || !(1.0..=500.0).contains(&perf_percent) {
        return None;
    }
    Some((base_mhz * perf_percent / 100.0).round() as f32)
}

/// Zeiten aus `GetSystemTimes` (100-ns-Einheiten). „kernel“ enthält die Leerlaufzeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

/// Auslastung in % zwischen zwei Messungen. None = keine Zeit vergangen / Zähler übergelaufen.
pub fn cpu_load(prev: CpuTimes, now: CpuTimes) -> Option<f32> {
    let idle = now.idle.checked_sub(prev.idle)?;
    let total = now.kernel.checked_sub(prev.kernel)?.checked_add(now.user.checked_sub(prev.user)?)?;
    if total == 0 {
        return None;
    }
    let busy = total.saturating_sub(idle);
    Some(((busy as f64 / total as f64 * 1000.0).round() / 10.0).clamp(0.0, 100.0) as f32)
}

/// PDH-Instanz einer Thermalzone → Anzeige: "\_TZ.TZ00" → "_TZ.TZ00".
pub fn zone_label(instance: &str) -> String {
    let t = instance.trim().trim_start_matches('\\');
    if t.is_empty() {
        "ohne Namen".into()
    } else {
        t.chars().filter(|c| !c.is_control()).take(40).collect()
    }
}

// ---------------------------------------------------------------------------
// Anfrage und Antwort (JSON zum Frontend)
// ---------------------------------------------------------------------------

/// Welche Gruppen in dieser Runde gelesen werden sollen.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TempsRequest {
    pub cpu: bool,
    pub gpu: bool,
    pub drives: bool,
    pub zones: bool,
    /// true = Sitzung offen halten (Temps-Seite pollt); false = Einmal-Messung
    pub keep: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuBlock {
    pub name: Val<String>,
    /// "intel" | "amd" | "other"
    pub vendor: &'static str,
    /// % gesamt; die erste Messung einer Sitzung hat noch keinen Vergleichswert
    pub load: Val<f32>,
    /// MHz (ca.), Raten-Zähler: erst ab der zweiten Messung
    pub clock_mhz: Val<f32>,
    pub temp: Val<TempReading>,
    /// Was gemessen wird, z. B. "Package" oder "Tctl"
    pub temp_label: Option<String>,
    /// Zusatz, z. B. „Tctl, kann vom echten Wert abweichen“
    pub temp_note: Option<String>,
    /// true = für die CPU-Temperatur fehlt die optionale Treiber-Komponente (PawnIO)
    pub needs_driver: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuBlock {
    pub name: String,
    /// "nvidia" | "amd" | "intel" | "microsoft" | "other"
    pub vendor: &'static str,
    /// "nvml" | "windows" (D3DKMT, wie der Task-Manager) | "none"
    pub source: &'static str,
    /// integrierte Grafik (teilt sich Chip und Sensor mit der CPU)
    pub integrated: bool,
    /// Microsoft-Basistreiber: keine Sensorwerte möglich
    pub basic_driver: bool,
    pub temp: Val<TempReading>,
    pub fan_percent: Val<u32>,
    pub fan_rpm: Val<u32>,
    pub clock_mhz: Val<u32>,
    pub load: Val<u32>,
    pub power_w: Val<f32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveTemp {
    pub index: u32,
    pub model: Val<String>,
    /// wie `storage::PhysicalDisk::kind`
    pub kind: String,
    pub temp: Val<TempReading>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneTemp {
    /// "_TZ.TZ00"
    pub name: String,
    /// °C – ohne Einordnung: Zuordnung und Genauigkeit legt der Hersteller fest
    pub value: f32,
}

/// Ergebnis einer Messrunde. Nicht angefragte Gruppen sind `null`.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TempsSnapshot {
    pub cpu: Option<CpuBlock>,
    pub gpus: Option<Val<Vec<GpuBlock>>>,
    pub drives: Option<Val<Vec<DriveTemp>>>,
    pub zones: Option<Val<Vec<ZoneTemp>>>,
}

// ---------------------------------------------------------------------------
// Sitzung
// ---------------------------------------------------------------------------

use std::sync::Mutex;

/// Offene Handles zwischen zwei Messrunden. Drop gibt alles frei (PDH, NVML, Adapter).
#[derive(Default)]
struct Session {
    times: Option<CpuTimes>,
    cpu_counters: Option<Result<crate::pdh::CpuCounters, String>>,
    zone_counters: Option<Result<crate::pdh::ZoneCounters, String>>,
    gpus: Option<crate::gpu::GpuReader>,
    drives: Option<Result<Vec<crate::storage::PhysicalDisk>, String>>,
    cpu_name: Option<Val<String>>,
    /// PawnIO-Modul (ein Geräte-Handle pro Sitzung, beim Freigeben geschlossen)
    cpu_temp: Option<crate::cpu_temp::Reader>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

impl Session {
    fn read(&mut self, req: &TempsRequest) -> TempsSnapshot {
        TempsSnapshot {
            cpu: req.cpu.then(|| self.cpu()),
            gpus: req.gpu.then(|| self.gpus.get_or_insert_with(crate::gpu::GpuReader::open).read()),
            drives: req.drives.then(|| self.drives()),
            zones: req.zones.then(|| self.zones()),
        }
    }

    fn cpu(&mut self) -> CpuBlock {
        let name = self.cpu_name.get_or_insert_with(crate::pdh::cpu_name).clone();
        let vendor = crate::pdh::cpu_vendor();
        // Auslastung: Vergleich mit der letzten Messung dieser Sitzung
        let now = crate::pdh::system_times();
        let load = match (self.times, now) {
            (Some(prev), Some(now)) => cpu_load(prev, now).map(Val::ok).unwrap_or_else(|| Val::na("Noch kein Vergleichswert.")),
            (_, None) => Val::na("Windows liefert die Prozessorzeiten nicht."),
            (None, Some(_)) => Val::na("Erste Messung – der Wert erscheint nach etwa einer Sekunde."),
        };
        if now.is_some() {
            self.times = now;
        }
        // Takt: PDH-Zähler (englische Namen, siehe pdh.rs)
        let counters = self.cpu_counters.get_or_insert_with(crate::pdh::CpuCounters::open);
        let clock_mhz = match counters {
            Ok(c) => c.clock_mhz(),
            Err(e) => Val::na(e.clone()),
        };
        // Temperatur: PawnIO (nur feste Register, siehe cpu_temp.rs)
        let name_text = match &name {
            Val::Ok { v } => v.clone(),
            _ => String::new(),
        };
        let t = self.cpu_temp.get_or_insert_with(|| crate::cpu_temp::Reader::open(&name_text)).read();
        CpuBlock { name, vendor, load, clock_mhz, temp: t.temp, temp_label: t.label, temp_note: t.note, needs_driver: t.needs_driver }
    }

    fn drives(&mut self) -> Val<Vec<DriveTemp>> {
        let list = match self.drives.get_or_insert_with(crate::storage::physical_disks) {
            Ok(l) => l.clone(),
            Err(e) => return Val::na(e.clone()),
        };
        Val::ok(
            list.into_iter()
                .map(|d| DriveTemp { temp: crate::smart::drive_temperature(d.index, &d.kind), index: d.index, model: d.model, kind: d.kind })
                .collect(),
        )
    }

    fn zones(&mut self) -> Val<Vec<ZoneTemp>> {
        match self.zone_counters.get_or_insert_with(crate::pdh::ZoneCounters::open) {
            Ok(z) => z.read(),
            Err(e) => Val::na(e.clone()),
        }
    }
}

/// Eine Messrunde. `keep` = Sitzung offen halten (Temps-Seite), sonst Einmal-Messung.
pub fn read(req: &TempsRequest) -> TempsSnapshot {
    let mut guard = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    if req.keep && guard.is_none() {
        *guard = Some(Session::default());
    }
    match guard.as_mut() {
        Some(s) => s.read(req),
        // Einmal-Messung ohne offene Seite: kurze Sitzung, wird hier gleich wieder freigegeben
        None => Session::default().read(req),
    }
}

/// Alles freigeben (PDH-Abfragen schliessen, NVML entladen …).
pub fn release() {
    let old = SESSION.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(old);
}

#[tauri::command]
pub async fn temps_read(request: TempsRequest) -> Result<TempsSnapshot, String> {
    crate::blocking(move || Ok(read(&request))).await
}

/// Die Temps-Seite ist nicht mehr sichtbar → Sitzung beenden.
#[tauri::command]
pub async fn temps_release() -> Result<(), String> {
    crate::blocking(|| {
        release();
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standardschwellen() {
        let cpu = limits_for(SensorKind::Cpu, None, None);
        assert_eq!((cpu.warm, cpu.hot, cpu.source), (80.0, 90.0, "default"));
        assert_eq!(level(79.0, &cpu), "ok");
        assert_eq!(level(79.4, &cpu), "ok");
        assert_eq!(level(79.6, &cpu), "warm", "gerundet 80 → warm, passt zur Anzeige");
        assert_eq!(level(89.0, &cpu), "warm");
        assert_eq!(level(90.0, &cpu), "hot");
        let ssd = limits_for(SensorKind::Ssd, None, None);
        assert_eq!((ssd.warm, ssd.hot), (65.0, 75.0));
        assert_eq!(level(64.0, &ssd), "ok");
        assert_eq!(level(70.0, &ssd), "warm");
        assert_eq!(level(75.0, &ssd), "hot");
        let hdd = limits_for(SensorKind::Hdd, None, None);
        assert_eq!((hdd.warm, hdd.hot), (45.0, 55.0));
        assert_eq!(level(44.0, &hdd), "ok");
        assert_eq!(level(50.0, &hdd), "warm");
        assert_eq!(level(55.0, &hdd), "hot");
        let gpu = limits_for(SensorKind::Gpu, None, None);
        assert_eq!((gpu.warm, gpu.hot), (80.0, 90.0));
        assert_eq!(SensorKind::for_disk("hdd"), SensorKind::Hdd);
        assert_eq!(SensorKind::for_disk("nvme-ssd"), SensorKind::Ssd);
        assert_eq!(SensorKind::for_disk("usb"), SensorKind::Ssd);
    }

    #[test]
    fn geraeteschwellen_haben_vorrang() {
        let l = limits_for(SensorKind::Ssd, Some(84.0), Some(88.0));
        assert_eq!((l.warm, l.hot, l.source), (84.0, 88.0, "device"), "NVMe meldet WCTEMP/CCTEMP");
        assert_eq!(level(70.0, &l), "ok", "mit Geräteschwellen ist 70 °C noch normal");
        assert_eq!(level(85.0, &l), "warm");
        let hdd = limits_for(SensorKind::Hdd, Some(50.0), Some(60.0));
        assert_eq!(hdd.source, "device");
    }

    #[test]
    fn unplausible_geraeteschwellen_werden_ignoriert() {
        for (w, c) in [
            (Some(0.0), Some(0.0)),         // „meldet keine“
            (Some(84.0), None),             // nur eine
            (None, Some(88.0)),
            (Some(90.0), Some(80.0)),       // vertauscht
            (Some(85.0), Some(85.0)),       // gleich
            (Some(20.0), Some(30.0)),       // zu tief
            (Some(200.0), Some(255.0)),     // Platzhalter
            (Some(-1.0), Some(-1.0)),
        ] {
            assert_eq!(limits_for(SensorKind::Ssd, w, c).source, "default", "{w:?}/{c:?}");
        }
    }

    #[test]
    fn messwert_pruefen() {
        let l = limits_for(SensorKind::Cpu, None, None);
        let r = reading(45.27, l).unwrap();
        assert_eq!(r.value, 45.3);
        assert_eq!(r.level, "ok");
        assert_eq!(reading(95.0, l).unwrap().level, "hot");
        assert!(reading(f32::NAN, l).is_none());
        assert!(reading(-50.0, l).is_none());
        assert!(reading(151.0, l).is_none());
        assert!(reading(-40.0, l).is_some());
    }

    #[test]
    fn kelvin_umrechnung() {
        assert_eq!(deci_kelvin_to_c(3131.5), Some(40.0));
        assert_eq!(deci_kelvin_to_c(2731.5), Some(0.0));
        assert_eq!(deci_kelvin_to_c(0.0), None, "0 = kein Wert");
        assert_eq!(deci_kelvin_to_c(-5.0), None);
        assert_eq!(deci_kelvin_to_c(f64::NAN), None);
        assert_eq!(deci_kelvin_to_c(9999.0), None, "726 °C ist unplausibel");
        assert_eq!(kelvin_to_c(300.15), Some(27.0));
        assert_eq!(kelvin_to_c(0.0), None);
        assert_eq!(kelvin_to_c(1000.0), None);
        assert_eq!(deci_celsius_to_c(455), Some(45.5));
        assert_eq!(deci_celsius_to_c(0), None, "Treiber meldet nichts");
        assert_eq!(deci_celsius_to_c(65_000), None);
    }

    #[test]
    fn takt_wie_taskmanager() {
        assert_eq!(clock_mhz(2400.0, 150.0), Some(3600.0), "Turbo über 100 %");
        assert_eq!(clock_mhz(1100.0, 72.3), Some(795.0));
        assert_eq!(clock_mhz(0.0, 100.0), None);
        assert_eq!(clock_mhz(2400.0, 0.0), None, "erste Messung des Raten-Zählers");
        assert_eq!(clock_mhz(2400.0, 900.0), None);
    }

    #[test]
    fn auslastung_aus_systemzeiten() {
        let a = CpuTimes { idle: 1000, kernel: 1500, user: 500 };
        // 1000 Einheiten vergangen (kernel +600, user +400), davon 750 Leerlauf → 25 %
        let b = CpuTimes { idle: 1750, kernel: 2100, user: 900 };
        assert_eq!(cpu_load(a, b), Some(25.0));
        assert_eq!(cpu_load(a, a), None, "keine Zeit vergangen");
        let back = CpuTimes { idle: 10, kernel: 10, user: 10 };
        assert_eq!(cpu_load(a, back), None, "Zähler zurückgesetzt");
        // Leerlauf grösser als Gesamtzeit (Rundung im System) → 0 %, nie negativ
        let odd = CpuTimes { idle: 3000, kernel: 1600, user: 500 };
        assert_eq!(cpu_load(a, odd), Some(0.0));
    }

    #[test]
    fn thermalzonen_namen() {
        assert_eq!(zone_label(r"\_TZ.TZ00"), "_TZ.TZ00");
        assert_eq!(zone_label("_TZ.THM0"), "_TZ.THM0");
        assert_eq!(zone_label("  "), "ohne Namen");
        assert_eq!(zone_label("A\u{0}B"), "AB");
    }

    #[test]
    fn json_der_messrunde() {
        let snap = TempsSnapshot {
            drives: Some(Val::ok(vec![DriveTemp {
                index: 0,
                model: Val::ok("Samsung SSD".into()),
                kind: "nvme-ssd".into(),
                temp: Val::ok(reading(41.0, limits_for(SensorKind::Ssd, Some(84.0), Some(88.0))).unwrap()),
            }])),
            ..Default::default()
        };
        let json = serde_json::to_string(&snap).unwrap();
        assert!(json.contains(r#""cpu":null"#));
        assert!(json.contains(r#""limits":{"warm":84.0,"hot":88.0,"source":"device"}"#), "{json}");
        assert!(json.contains(r#""level":"ok""#));
    }
}
