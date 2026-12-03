// Mock für das Modul „Temps“ und die SMART-Details (nur im Browser, `npm run dev`).
//
//   ?temps=intel    (Standard) Notebook mit Intel-CPU, Iris-Xe-Grafik, NVMe-SSD, ACPI-Zone
//   ?temps=amd      Ryzen mit integrierter Radeon (meldet keine Temperatur), SATA-SSD + HDD
//   ?temps=nvidia   Intel-CPU + Intel UHD + NVIDIA (NVML: Temperatur, Lüfter, Takt, Last, Leistung)
//   ?temps=hot      warm/heiss: CPU 92 °C (mit Treiber), GPU 86 °C, HDD 57 °C
//   ?temps=partial  einzelne Werte „nicht verfügbar“ (USB-Platte, Grafik ohne Temperatur)
//   ?temps=none     nichts messbar: Microsoft-Basistreiber, keine ACPI-Zone, Laufwerke ohne Wert
//   ?smart=healthy (Standard) · ?smart=worn (Verschleiss, Sektorfehler) · ?smart=none (nicht unterstützt)
//   ?pawnio=ready   CPU-Temperatur vorhanden (sonst „Treiber nötig“); weitere Zustände: mock-pawnio.ts
// Werte bekommen ein leichtes Rauschen, damit Verlauf und Min/Max etwas zeigen.
import type { Val } from "./infotypes";
import { infoStorage } from "./mock-info";
import { mockPawnioState } from "./mock-pawnio";
import { CPU_HOT_C, CPU_WARM_C, GPU_HOT_C, GPU_WARM_C, HDD_HOT_C, HDD_WARM_C, levelOf, SSD_HOT_C, SSD_WARM_C } from "./tempsutil";
import type { AtaAttr, CpuBlock, DriveTemp, GpuBlock, Limits, SmartDetails, TempReading, TempsRequest, TempsSnapshot, ZoneTemp } from "./temptypes";

const params = new URLSearchParams(location.search);
const scenario = params.get("temps") ?? "intel";
const smartScenario = params.get("smart") ?? "healthy";
const isAdmin = params.get("admin") === "1";
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

const ok = <T,>(v: T): Val<T> => ({ s: "ok", v });
const na = <T,>(why: string): Val<T> => ({ s: "na", why });

/** Zufallsweg um einen Grundwert (bleibt in ±spread). */
const walkers = new Map<string, number>();
function noisy(key: string, base: number, spread = 3): number {
  const prev = walkers.get(key) ?? base;
  let next = prev + (Math.random() - 0.5) * spread * 0.6;
  next = Math.max(base - spread, Math.min(base + spread, next));
  walkers.set(key, next);
  return Math.round(next * 10) / 10;
}

const reading = (value: number, limits: Limits): Val<TempReading> => ok({ value, limits, level: levelOf(value, limits.warm, limits.hot) });
const def = (warm: number, hot: number): Limits => ({ warm, hot, source: "default" });

/** Temperatur-Teil der Prozessor-Karte – wie cpu_temp.rs je nach PawnIO-Zustand. */
function cpuTemp(amd: boolean, base: number): Pick<CpuBlock, "temp" | "tempLabel" | "tempNote" | "needsDriver"> {
  const st = mockPawnioState();
  if (st === "ready")
    return {
      temp: reading(noisy("cpu", base, 4), def(CPU_WARM_C, CPU_HOT_C)),
      tempLabel: amd ? "Tctl" : "CPU-Paket",
      tempNote: amd ? "AMD-Steuerwert (Tctl). Bei einigen Modellen liegt er absichtlich etwas über der echten Temperatur." : null,
      needsDriver: false,
    };
  if (st === "admin") return { temp: { s: "admin" }, tempLabel: null, tempNote: null, needsDriver: false };
  if (st === "reboot" || st === "error")
    return { temp: na("PawnIO ist installiert, der Treiber läuft aber nicht. Oft hilft ein Neustart von Windows."), tempLabel: null, tempNote: null, needsDriver: false };
  return { temp: na("Die CPU-Temperatur stellt Windows nicht von sich aus bereit."), tempLabel: null, tempNote: null, needsDriver: true };
}

function cpu(): CpuBlock {
  const amd = scenario === "amd";
  const hot = scenario === "hot";
  const name = amd ? "AMD Ryzen 5 7530U with Radeon Graphics" : scenario === "nvidia" ? "13th Gen Intel(R) Core(TM) i7-13700H" : "13th Gen Intel(R) Core(TM) i5-1335U";
  const base = hot ? 92 : amd ? 58 : 54;
  return {
    name: ok(name),
    vendor: amd ? "amd" : "intel",
    load: ok(noisy("load", hot ? 88 : 14, hot ? 6 : 10)),
    clockMhz: ok(Math.round(noisy("clock", hot ? 3400 : 1900, 500))),
    ...cpuTemp(amd, base),
  };
}

const nvRest = (w: string): Pick<GpuBlock, "fanPercent" | "clockMhz" | "load" | "powerW"> => ({
  fanPercent: na(w),
  clockMhz: na(w),
  load: na(w),
  powerW: na(w),
});
const ONLY_NVML = "Diesen Wert liest Sys-Conf nur bei NVIDIA-Grafik (NVML).";
const INTEGRATED = "Integrierte Grafik teilt sich den Sensor mit der CPU.";

function gpus(): Val<GpuBlock[]> {
  const intel = (name: string): GpuBlock => ({
    name,
    vendor: "intel",
    source: "windows",
    integrated: true,
    basicDriver: false,
    temp: na(INTEGRATED),
    fanRpm: na("Kein Lüfter gemeldet."),
    ...nvRest(ONLY_NVML),
  });
  const nvidia = (base: number): GpuBlock => ({
    name: "NVIDIA RTX A2000 8GB Laptop GPU",
    vendor: "nvidia",
    source: "nvml",
    integrated: false,
    basicDriver: false,
    temp: reading(noisy("gpu", base, 3), def(GPU_WARM_C, GPU_HOT_C)),
    fanPercent: ok(Math.round(noisy("fan", base > 80 ? 72 : 34, 5))),
    fanRpm: na("Der NVIDIA-Treiber meldet diesen Wert nicht."),
    clockMhz: ok(Math.round(noisy("gclk", base > 80 ? 1650 : 1215, 80))),
    load: ok(Math.round(noisy("gload", base > 80 ? 96 : 23, 8))),
    powerW: ok(Math.round(noisy("gpw", base > 80 ? 78 : 18.5, 4) * 10) / 10),
  });
  switch (scenario) {
    case "amd":
      return ok([
        {
          name: "AMD Radeon(TM) Graphics",
          vendor: "amd",
          source: "windows",
          integrated: true,
          basicDriver: false,
          temp: na("Der AMD-Treiber meldet keine Temperatur. Bei integrierter Radeon-Grafik deckt die CPU-Temperatur den gemeinsamen Chip ab."),
          fanRpm: na("Kein Lüfter gemeldet."),
          ...nvRest(ONLY_NVML),
        },
      ]);
    case "nvidia":
      return ok([nvidia(61), intel("Intel(R) UHD Graphics")]);
    case "hot":
      return ok([nvidia(86), intel("Intel(R) UHD Graphics")]);
    case "partial":
      return ok([{ ...nvidia(60), temp: na("Der Grafiktreiber meldet keine Temperatur."), powerW: na("Der NVIDIA-Treiber meldet diesen Wert nicht.") }]);
    case "none":
      return ok([
        {
          name: "Microsoft Basic Display Adapter",
          vendor: "microsoft",
          source: "none",
          integrated: false,
          basicDriver: true,
          temp: na("Kein Hersteller-Treiber installiert – mit dem Microsoft-Basistreiber sind keine Sensorwerte möglich."),
          ...nvRest("Kein Hersteller-Treiber installiert – mit dem Microsoft-Basistreiber sind keine Sensorwerte möglich."),
          fanRpm: na("Kein Hersteller-Treiber installiert – mit dem Microsoft-Basistreiber sind keine Sensorwerte möglich."),
        },
      ]);
    default:
      return ok([intel("Intel(R) Iris(R) Xe Graphics")]);
  }
}

const NOT_PASSED = "Der Treiber reicht diese Abfrage nicht durch (häufig bei Intel RST/VMD, RAID-Controllern und USB-Gehäusen).";

function drives(): Val<DriveTemp[]> {
  // Samsung meldet eigene Schwellen (Warning/Critical) – die haben Vorrang
  const samsung: Limits = { warm: 82, hot: 85, source: "device" };
  switch (scenario) {
    case "amd":
      return ok([
        { index: 0, model: ok("CT500MX500SSD1"), kind: "sata-ssd", temp: reading(noisy("d0", 36, 1), def(SSD_WARM_C, SSD_HOT_C)) },
        { index: 1, model: ok("WDC WD20EZRZ-00Z5HB0"), kind: "hdd", temp: reading(noisy("d1", 38, 1), def(HDD_WARM_C, HDD_HOT_C)) },
      ]);
    case "hot":
      return ok([
        { index: 0, model: ok("SAMSUNG MZVL2512HCJQ-00BL7"), kind: "nvme-ssd", temp: reading(noisy("d0", 83, 1), samsung) },
        { index: 1, model: ok("ST1000DM010-2EP102"), kind: "hdd", temp: reading(noisy("d1", 57, 1), def(HDD_WARM_C, HDD_HOT_C)) },
      ]);
    case "partial":
      return ok([
        { index: 0, model: ok("SAMSUNG MZVL2512HCJQ-00BL7"), kind: "nvme-ssd", temp: reading(noisy("d0", 44, 1), samsung) },
        { index: 1, model: ok("Samsung Portable SSD T7"), kind: "usb", temp: na("USB-Laufwerke geben diese Werte meist nicht an Windows weiter.") },
      ]);
    case "none":
      return ok([{ index: 0, model: ok("INTEL SSDPEKNW512G8"), kind: "nvme-ssd", temp: na(NOT_PASSED) }]);
    default:
      return ok([{ index: 0, model: ok("SAMSUNG MZVL2512HCJQ-00BL7"), kind: "nvme-ssd", temp: reading(noisy("d0", 41, 1.5), samsung) }]);
  }
}

function zones(): Val<ZoneTemp[]> {
  if (scenario === "none") return ok([]);
  const list: ZoneTemp[] = [{ name: "_TZ.TZ00", value: noisy("z0", scenario === "hot" ? 78 : 48, 1) }];
  if (scenario === "intel" || scenario === "hot") list.push({ name: "_TZ.TZ01", value: noisy("z1", 28, 0.5) });
  return ok(list);
}

export async function tempsRead(req: TempsRequest): Promise<TempsSnapshot> {
  await delay(30);
  return {
    cpu: req.cpu ? cpu() : null,
    gpus: req.gpu ? gpus() : null,
    drives: req.drives ? drives() : null,
    zones: req.zones ? zones() : null,
  };
}

export async function tempsRelease(): Promise<void> {}

// ---- SMART -------------------------------------------------------------------------

const ATA_NAMES: Record<number, string> = {
  5: "Neu zugewiesene Sektoren",
  9: "Betriebsstunden",
  12: "Einschaltvorgänge",
  177: "Verschleiss (herstellerabhängig)",
  194: "Temperatur",
  197: "Ausstehende Sektoren",
  198: "Nicht korrigierbare Sektoren",
  199: "CRC-Fehler (Kabel/Schnittstelle)",
};

function ata(id: number, raw: number, unit = "", current = 100, mark: AtaAttr["mark"] = null): AtaAttr {
  return { id, name: ATA_NAMES[id] ?? `Attribut ${id}`, current, worst: current, raw, value: raw, unit, mark };
}

export async function smartDetails(index: number): Promise<Val<SmartDetails>> {
  await delay(350);
  const st = await infoStorage();
  const disk = st.disks.s === "ok" ? st.disks.v.find((d) => d.index === index) : undefined;
  if (!disk) return na("Das Laufwerk ist nicht mehr vorhanden.");
  if (disk.kind === "usb") return na("USB-Laufwerke geben diese Werte meist nicht an Windows weiter.");
  if (disk.kind === "sd") return na("SD-Karten und eMMC-Speicher melden diese Werte nicht.");
  if (smartScenario === "none") return na(NOT_PASSED);
  const worn = smartScenario === "worn";
  if (disk.kind === "nvme-ssd") {
    const warnings = worn ? ["Reserve unter dem Grenzwert"] : [];
    return ok({
      protocol: "nvme",
      nvme: {
        criticalWarning: worn ? 1 : 0,
        criticalWarnings: warnings,
        temperatureC: 41,
        availableSpare: worn ? 8 : 100,
        spareThreshold: 10,
        percentageUsed: worn ? 103 : 7,
        dataReadBytes: worn ? 412_300_000_000_000 : 48_900_000_000_000,
        dataWrittenBytes: worn ? 655_100_000_000_000 : 31_200_000_000_000,
        powerCycles: worn ? 9876 : 1432,
        powerOnHours: worn ? 31_870 : 2_975,
        unsafeShutdowns: worn ? 412 : 61,
        mediaErrors: worn ? 17 : 0,
      },
      ata: null,
      marks: worn
        ? [
            { level: "err", text: "Das Laufwerk meldet eine kritische Warnung: Reserve unter dem Grenzwert." },
            { level: "warn", text: "Laut Hersteller ist die vorgesehene Lebensdauer erreicht." },
          ]
        : [],
    });
  }
  // SATA: SMART_RCV_DRIVE_DATA braucht Lese-/Schreibzugriff → nur mit Adminrechten
  if (!isAdmin) return { s: "admin" };
  const hdd = disk.kind === "hdd";
  const attrs: AtaAttr[] = [
    ata(5, worn ? 24 : 0, "", worn ? 97 : 100, worn ? "warn" : null),
    ata(9, worn ? 41_230 : 12_480, "h"),
    ata(12, worn ? 5210 : 1830),
    ...(hdd ? [] : [ata(177, 0, "", worn ? 61 : 98)]),
    ata(194, hdd ? 38 : 36, "°C"),
    ata(197, worn ? 3 : 0, "", 100, worn ? "warn" : null),
    ata(198, worn ? 1 : 0, "", 100, worn ? "warn" : null),
    ata(199, 0),
  ];
  return ok({
    protocol: "ata",
    nvme: null,
    ata: attrs,
    marks: worn
      ? [
          { level: "warn", text: "24 Sektoren wurden bereits ersetzt (neu zugewiesen)." },
          { level: "warn", text: "3 Sektoren sind zurzeit nicht lesbar und warten auf Neuzuweisung." },
          { level: "warn", text: "1 Sektor konnte nicht korrigiert werden." },
        ]
      : [],
  });
}
