// Mock für das Modul „Infos“ (nur im Browser, `npm run dev`).
//
//   ?info=laptop   (Standard) Lenovo ThinkPad, Intel i5-1335U, Akku
//   ?info=desktop  HP-Tower mit AMD Ryzen, 2 von 4 Steckplätzen, kein Akku
//   ?info=minipc   Mini-PC mit Intel N100, verlöteter LPDDR5 (ein Riegel), eMMC, kein Akku
//   ?info=oem      Eigenbau mit Platzhaltern („To Be Filled By O.E.M.“, „Default string“)
//   ?info=partial  mehrere Werte „nicht verfügbar“ / „nur mit Adminrechten“
//   ?battery=worn  Akku bei ca. 45 %   ·   ?battery=none  kein Akku
//   ?software=many 2000 Programme (Grenze 500 Zeilen testen)
//   ?serial=long   zwei Laufwerke mit sehr langer Seriennummer (~40 Zeichen) und langem Modellnamen
//                  (Etappe 6: Spalte „Gesundheit“ darf nie überdeckt werden)
//   ?admin=1, ?win=10 wirken wie bisher
import type { BatteryInfo, DiskHealth, HardwareInfo, MemModule, Program, StorageInfo, SystemInfo, Val } from "./infotypes";

const params = new URLSearchParams(location.search);
const scenario = params.get("info") ?? "laptop";
const batteryParam = params.get("battery");
const longSerial = params.get("serial") === "long";
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));
const now = Math.floor(Date.now() / 1000);

const ok = <T,>(v: T): Val<T> => ({ s: "ok", v });
const na = <T,>(why: string): Val<T> => ({ s: "na", why });
const empty = <T,>(raw: string): Val<T> => ({ s: "empty", raw });
const admin = <T,>(): Val<T> => ({ s: "admin" });
const partial = scenario === "partial";
/** Im Szenario „partial“ einzelne Werte ausfallen lassen */
const maybe = <T,>(v: Val<T>, fail: "na" | "admin" = "na"): Val<T> =>
  partial ? (fail === "admin" ? admin<T>() : na<T>("Simulierter Fehler (?info=partial).")) : v;

const GB = 1024 * 1024 * 1024;

export async function infoSystem(): Promise<SystemInfo> {
  await delay(450);
  const isAdmin = params.get("admin") === "1";
  const device = (() => {
    switch (scenario) {
      case "desktop":
        return {
          manufacturer: ok("HP"),
          model: ok("HP EliteDesk 805 G6 Small Form Factor PC"),
          modelCode: null,
          serial: ok("CZC1234ABC"),
          chassis: ok("Platzsparend (SFF)"),
          portable: false,
          boardManufacturer: ok("HP"),
          boardModel: ok("8735"),
          biosVendor: ok("HP"),
          biosVersion: ok("S13 Ver. 02.15.00"),
          biosDate: ok("2024-02-07"),
        };
      case "minipc":
        return {
          manufacturer: ok("AZW"),
          model: ok("EQ12"),
          modelCode: null,
          serial: empty<string>("Default string"),
          chassis: ok("Mini-PC"),
          portable: false,
          boardManufacturer: ok("AZW"),
          boardModel: ok("EQ12"),
          biosVendor: ok("American Megatrends International, LLC."),
          biosVersion: ok("EQ12 1.27"),
          biosDate: ok("2023-09-26"),
        };
      case "oem":
        return {
          manufacturer: empty<string>("To Be Filled By O.E.M."),
          model: empty<string>("To Be Filled By O.E.M."),
          modelCode: null,
          serial: empty<string>("To Be Filled By O.E.M."),
          chassis: ok("Desktop"),
          portable: false,
          boardManufacturer: ok("ASRock"),
          boardModel: ok("B450M Pro4"),
          biosVendor: ok("American Megatrends Inc."),
          biosVersion: ok("P5.60"),
          biosDate: ok("2021-03-12"),
        };
      default:
        return {
          manufacturer: ok("LENOVO"),
          model: ok("ThinkPad E14 Gen 5"),
          modelCode: "21JK0047GE",
          serial: ok("PF4K2M9X"),
          chassis: ok("Notebook"),
          portable: true,
          boardManufacturer: ok("LENOVO"),
          boardModel: ok("21JK0047GE"),
          biosVendor: ok("LENOVO"),
          biosVersion: ok("R2AET35W (1.15 )"),
          biosDate: maybe(ok("2024-03-14")),
        };
    }
  })();
  const oldBox = scenario === "oem";
  return {
    device: {
      ...device,
      bootMode: ok(oldBox ? "Legacy (BIOS)" : "UEFI"),
      secureBoot: ok(oldBox ? "unsupported" : scenario === "minipc" ? "off" : "on"),
      tpm: maybe(ok(oldBox ? { present: false, version: "", ready: false } : { present: true, version: "2.0", ready: true })),
    },
    windows: {
      installDate: ok(now - 412 * 86400),
      bootTime: ok(now - (3 * 86400 + 4 * 3600 + 12 * 60)),
      uptimeSec: ok(3 * 86400 + 4 * 3600 + 12 * 60),
      fastStartup: scenario !== "desktop",
      activation: maybe(ok(oldBox ? "notification" : "activated")),
      license: maybe(ok(scenario === "desktop" ? "Volumen" : oldBox ? "Retail" : "OEM"), "admin"),
      partialKey: maybe(ok(scenario === "desktop" ? "3V66T" : "T83GX")),
    },
    user: {
      computerName: "DESKTOP-MOCK42",
      userName: ok(scenario === "desktop" ? "FIRMA\\m.muster" : "DESKTOP-MOCK42\\Muster"),
      adminMember: ok(scenario !== "desktop"),
      elevated: isAdmin,
      // Firmen-Notebook: Entra ID; Desktop: Hybrid (Domäne + Entra ID); sonst Arbeitsgruppe
      joinType: ok(scenario === "laptop" ? "entra" : scenario === "desktop" ? "hybrid" : "workgroup"),
      joinName: ok(scenario === "laptop" ? "Muster AG" : scenario === "desktop" ? "firma.local · Muster AG" : "WORKGROUP"),
    },
    region: {
      uiLanguage: ok("Deutsch (Schweiz) · de-CH"),
      format: ok("Deutsch (Schweiz) · de-CH"),
      timeZone: ok("(UTC+01:00) Amsterdam, Berlin, Bern, Rom, Stockholm, Wien"),
      keyboards: maybe(ok(["Deutsch (Schweiz)", "Französisch (Schweiz)"])),
      keyboardActive: maybe(ok("Deutsch (Schweiz)")),
    },
  };
}

function modules(): MemModule[] {
  const m = (slot: string, sizeMb: number, kind: string, form: string, speed: number, conf: number, maker: string, part: string, soldered = false): MemModule => ({
    slot,
    sizeMb,
    kind,
    form,
    speed,
    configuredSpeed: conf,
    manufacturer: ok(maker),
    partNumber: ok(part),
    soldered,
  });
  const emptySlot = (slot: string): MemModule => ({
    slot,
    sizeMb: 0,
    kind: null,
    form: null,
    speed: null,
    configuredSpeed: null,
    manufacturer: na("Steckplatz leer"),
    partNumber: na("Steckplatz leer"),
    soldered: false,
  });
  switch (scenario) {
    case "desktop":
      return [
        m("DIMM1", 8192, "DDR4", "DIMM", 3200, 3200, "Samsung", "M378A1K43EB2-CWE"),
        emptySlot("DIMM2"),
        m("DIMM3", 8192, "DDR4", "DIMM", 3200, 3200, "Samsung", "M378A1K43EB2-CWE"),
        emptySlot("DIMM4"),
      ];
    case "minipc":
      return [m("Controller0-ChannelA-DIMM0", 16384, "LPDDR5", "Chips auf der Platine", 4800, 4800, "Micron", "MT62F2G32D4DS-026", true)];
    case "oem":
      return [
        { ...m("DIMM_A2", 16384, "DDR4", "DIMM", 3600, 2133, "Kingston", "KF3600C18D4/16GX"), partNumber: empty("Undefined") },
        emptySlot("DIMM_A1"),
        { ...m("DIMM_B2", 16384, "DDR4", "DIMM", 3600, 2133, "Kingston", "KF3600C18D4/16GX"), manufacturer: empty("Unknown") },
        emptySlot("DIMM_B1"),
      ];
    default:
      return [m("DIMM 0", 16384, "DDR4", "SO-DIMM", 3200, 3200, "Samsung", "M471A2K43EB1-CWE"), emptySlot("DIMM 1")];
  }
}

export async function infoHardware(): Promise<HardwareInfo> {
  await delay(320);
  const mods = modules();
  const installed = mods.reduce((s, x) => s + x.sizeMb, 0) * 1024 * 1024;
  const usable = installed - (scenario === "minipc" ? 0.4 : 0.3) * GB;
  const used = usable * 0.58;
  const cpu = (() => {
    switch (scenario) {
      case "desktop":
        return { name: "AMD Ryzen 5 PRO 4650G with Radeon Graphics", short: "AMD Ryzen 5 PRO 4650G", vendor: "AMD", cores: 6, threads: 12, p: null, e: null, mhz: 3700, l2: 3072, l3: 8192 };
      case "minipc":
        return { name: "Intel(R) N100", short: "Intel N100", vendor: "Intel", cores: 4, threads: 4, p: null, e: null, mhz: 806, l2: 2048, l3: 6144 };
      case "oem":
        return { name: "AMD Ryzen 7 3700X 8-Core Processor", short: "AMD Ryzen 7 3700X 8-Core", vendor: "AMD", cores: 8, threads: 16, p: null, e: null, mhz: 3600, l2: 4096, l3: 32768 };
      default:
        return { name: "13th Gen Intel(R) Core(TM) i5-1335U", short: "Intel Core i5-1335U", vendor: "Intel", cores: 10, threads: 12, p: 2, e: 8, mhz: 1300, l2: 6656, l3: 12288 };
    }
  })();
  const gpus = (() => {
    switch (scenario) {
      case "desktop":
        return [{ name: "AMD Radeon(TM) Graphics", driverVersion: ok("31.0.21912.14"), driverDate: ok("2024-05-02"), provider: ok("Advanced Micro Devices, Inc."), memory: ok(512 * 1024 * 1024), shared: true, basicDriver: false }];
      case "minipc":
        return [{ name: "Microsoft Basic Display Adapter", driverVersion: ok("10.0.22621.3672"), driverDate: ok("2006-06-21"), provider: ok("Microsoft"), memory: na<number>("Der Treiber meldet keinen Grafikspeicher."), shared: true, basicDriver: true }];
      case "oem":
        return [{ name: "NVIDIA GeForce GTX 1660 SUPER", driverVersion: ok("32.0.15.5612"), driverDate: ok("2024-06-26"), provider: ok("NVIDIA"), memory: ok(6 * GB), shared: false, basicDriver: false }];
      default:
        return [{ name: "Intel(R) Iris(R) Xe Graphics", driverVersion: maybe(ok("31.0.101.5333")), driverDate: ok("2024-02-28"), provider: ok("Intel Corporation"), memory: ok(128 * 1024 * 1024), shared: true, basicDriver: false }];
    }
  })();
  const displays =
    scenario === "laptop" || !["desktop", "minipc", "oem"].includes(scenario)
      ? [
          { name: "Integrierter Bildschirm", internal: true, width: 1920, height: 1200, hz: 60, scale: 125, primary: true },
          { name: "DELL P2422H", internal: false, width: 1920, height: 1080, hz: 60, scale: 100, primary: false },
        ]
      : [{ name: scenario === "minipc" ? "Bildschirm" : "HP E24 G4", internal: false, width: 1920, height: 1080, hz: scenario === "minipc" ? 60 : 75, scale: 100, primary: true }];
  return {
    cpu: {
      name: ok(cpu.name),
      shortName: cpu.short,
      vendor: ok(cpu.vendor),
      cores: ok(cpu.cores),
      threads: ok(cpu.threads),
      pCores: cpu.p,
      eCores: cpu.e,
      baseMhz: ok(cpu.mhz),
      l2Kb: ok(cpu.l2),
      l3Kb: maybe(ok(cpu.l3)),
      virtualization: ok(scenario === "laptop" ? "hypervisor" : scenario === "oem" ? "off" : "on"),
    },
    memory: {
      installed: ok(installed),
      usable: ok(usable),
      used: ok(used),
      available: ok(usable - used),
      modules: partial ? na("Simulierter Fehler (?info=partial).") : ok(mods),
    },
    gpus: ok(gpus),
    displays: maybe(ok(displays)),
  };
}

export async function infoStorage(): Promise<StorageInfo> {
  await delay(260);
  const disks = (() => {
    if (longSerial)
      return [
        {
          index: 0,
          model: ok("SAMSUNG MZVL21T0HCLR-00BL7 NVMe Datacenter Edition PM9A1a"),
          serial: ok("0000_0000_0000_0001_00A0_7501_3D2E_4F1A."),
          size: ok(1024209543168),
          kind: "nvme-ssd" as const,
        },
        {
          index: 1,
          model: ok("WDC WDS200T2B0A-00SM50 WD Blue 3D NAND SATA SSD 2TB"),
          serial: ok("WD-WXB2E61ABCDE_2117A8800042_5001B448B9E3F2C1"),
          size: ok(2000398934016),
          kind: "sata-ssd" as const,
        },
      ];
    switch (scenario) {
      case "desktop":
        return [
          { index: 0, model: ok("SAMSUNG MZVLB256HBHQ-000H1"), serial: ok("S4DXNF0N123456"), size: ok(256060514304), kind: "nvme-ssd" as const },
          { index: 1, model: ok("ST1000DM010-2EP102"), serial: ok("ZN1ABCD2"), size: ok(1000204886016), kind: "hdd" as const },
        ];
      case "minipc":
        return [
          { index: 0, model: ok("AirDisk 512GB SSD"), serial: empty<string>("0000000000000000"), size: ok(512110190592), kind: "nvme-ssd" as const },
          { index: 1, model: ok("Kingston DataTraveler 3.0"), serial: ok("E0D55EA574F1F6B0E9B8"), size: ok(30943995904), kind: "usb" as const },
        ];
      case "oem":
        return [
          { index: 0, model: ok("CT500MX500SSD1"), serial: ok("2021E2A1B3C4"), size: ok(500107862016), kind: "sata-ssd" as const },
          { index: 1, model: ok("WDC WD20EZRZ-00Z5HB0"), serial: ok("WD-WCC4M1234567"), size: ok(2000398934016), kind: "hdd" as const },
        ];
      default:
        return [{ index: 0, model: ok("SAMSUNG MZVL2512HCJQ-00BL7"), serial: maybe(ok("S64KNX0T123456")), size: ok(512110190592), kind: "nvme-ssd" as const }];
    }
  })();
  const vol = (letter: string, label: string, fs: string, sizeGb: number, freeGb: number, system = false) => ({
    letter,
    label: label ? ok(label) : empty<string>(""),
    fs: ok(fs),
    size: ok(sizeGb * GB),
    free: ok(freeGb * GB),
    system,
    kind: "fixed" as const,
    remotePath: null,
    // im Mock: C: auf Laufwerk 0, alles andere auf Laufwerk 1
    diskIndex: system ? 0 : 1,
  });
  const netDrive = (letter: string, path: string) => ({
    letter,
    label: na<string>("Netzlaufwerke werden nicht abgefragt."),
    fs: na<string>("Netzlaufwerke werden nicht abgefragt."),
    size: na<number>("Netzlaufwerke werden nicht abgefragt."),
    free: na<number>("Netzlaufwerke werden nicht abgefragt."),
    system: false,
    kind: "network" as const,
    remotePath: path,
    diskIndex: null,
  });
  const volumes = (() => {
    if (longSerial)
      return [
        vol("C:", "Windows", "NTFS", 952, 573, true),
        vol("D:", "Projektarchiv und Datensicherung der Abteilung Buchhaltung 2019–2026", "NTFS", 1863, 912),
        netDrive("Z:", "\\\\fileserver-zuerich-01.firma.local\\abteilungen$\\buchhaltung\\archiv"),
      ];
    switch (scenario) {
      case "desktop":
        return [vol("C:", "Windows", "NTFS", 237, 21, true), vol("D:", "Daten", "NTFS", 931, 47), netDrive("H:", "\\\\fs01\\home$\\m.muster"), netDrive("S:", "\\\\fs01\\shared")];
      case "minipc":
        return [vol("C:", "", "NTFS", 476, 401, true), { ...vol("E:", "USB-STICK", "FAT32", 28.8, 3.1), kind: "removable" as const }];
      case "oem":
        return [vol("C:", "", "NTFS", 465, 18.5, true), vol("D:", "Spiele & Medien <alt>", "NTFS", 1863, 820)];
      default:
        return [vol("C:", "Windows", "NTFS", 476, 164, true), netDrive("Z:", "\\\\nas\\backup")];
    }
  })();
  return { disks: ok(disks), volumes: ok(volumes) };
}

export async function infoDiskHealth(): Promise<DiskHealth[]> {
  await delay(1600);
  if (partial) throw "Zeitüberschreitung bei der Abfrage.";
  if (scenario === "oem") return [{ index: 0, health: "healthy" }, { index: 1, health: "warning" }];
  return [{ index: 0, health: "healthy" }, { index: 1, health: scenario === "minipc" ? "unknown" : "healthy" }];
}

function hasBattery(): boolean {
  if (batteryParam === "none") return false;
  if (batteryParam === "worn") return true;
  return !["desktop", "minipc", "oem"].includes(scenario);
}

export async function infoBatteryPresent(): Promise<boolean> {
  return hasBattery();
}

export async function infoBattery(): Promise<BatteryInfo> {
  await delay(200);
  if (!hasBattery()) return { batteries: na("Kein Akku gefunden."), acOnline: true, charging: false, chargePct: null, remainingSec: null };
  const worn = batteryParam === "worn";
  const design = 57000;
  const full = worn ? 25650 : 49650;
  return {
    batteries: ok([
      {
        name: ok("5B10W51867"),
        manufacturer: ok("SMP"),
        chemistry: ok("Lithium-Polymer"),
        designMwh: ok(design),
        fullMwh: ok(full),
        cycles: worn ? ok(812) : partial ? na("nicht gemeldet") : ok(214),
        health: ok({ percent: Math.round((full / design) * 1000) / 10, capped: false }),
        chargePct: ok(worn ? 38 : 81),
      },
    ]),
    acOnline: !worn,
    charging: !worn,
    chargePct: worn ? 38 : 81,
    remainingSec: worn ? 3900 : null,
  };
}

const BASE_PROGRAMS: Program[] = [
  { name: "7-Zip 23.01 (x64)", version: "23.01", publisher: "Igor Pavlov", installDate: "2024-01-15", source: "machine", hidden: false },
  { name: "Adobe Acrobat (64-bit)", version: "24.002.20759", publisher: "Adobe", installDate: "2024-06-03", source: "machine", hidden: false },
  { name: "Google Chrome", version: "131.0.6778.86", publisher: "Google LLC", installDate: "2024-11-20", source: "machine", hidden: false },
  { name: "Microsoft 365 Apps for business - de-de", version: "16.0.18129.20158", publisher: "Microsoft Corporation", installDate: null, source: "machine", hidden: false },
  { name: "Microsoft Edge", version: "131.0.2903.70", publisher: "Microsoft Corporation", installDate: "2024-11-28", source: "machine", hidden: false },
  { name: "Microsoft Teams", version: "24295.605.3225.8804", publisher: "Microsoft", installDate: "2024-10-30", source: "user", hidden: false },
  { name: "Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.40.33810", version: "14.40.33810.0", publisher: "Microsoft Corporation", installDate: "2024-07-11", source: "machine", hidden: false },
  { name: "Microsoft Visual C++ 2022 X64 Minimum Runtime - 14.40.33810", version: "14.40.33810", publisher: "Microsoft Corporation", installDate: "2024-07-11", source: "machine", hidden: true },
  { name: "Mozilla Firefox (x64 de)", version: "133.0", publisher: "Mozilla", installDate: null, source: "machine", hidden: false },
  { name: "Notepad++ (64-bit x64)", version: "8.6.9", publisher: "Notepad++ Team", installDate: null, source: "machine", hidden: false },
  { name: "Lenovo Vantage Service", version: "4.1.30.0", publisher: "Lenovo Group Ltd.", installDate: "2024-02-02", source: "machine", hidden: false },
  { name: "Intel® Graphics Driver", version: "31.0.101.5333", publisher: "Intel Corporation", installDate: "2024-03-01", source: "machine", hidden: false },
  { name: "Update für Windows 10 für x64-basierte Systeme (KB5001716)", version: "8.94.0.0", publisher: "Microsoft Corporation", installDate: "2024-09-12", source: "machine", hidden: true },
  { name: "Office 16 Click-to-Run Extensibility Component", version: "16.0.18129.20116", publisher: "Microsoft Corporation", installDate: "2024-11-01", source: "machine", hidden: true },
  { name: "Zoom Workplace (64-bit)", version: "6.2.11 (52525)", publisher: "Zoom Video Communications, Inc.", installDate: "2024-11-05", source: "user", hidden: false },
  { name: "VLC media player", version: "3.0.21", publisher: "VideoLAN", installDate: "2024-06-10", source: "machine", hidden: false },
  { name: "Tool <Beta> & Co. \"Test\"", version: "0.9", publisher: "Hersteller <&>", installDate: "2024-08-08", source: "user", hidden: false },
];

export async function infoSoftware(): Promise<Program[]> {
  await delay(600);
  if (params.get("software") !== "many") return structuredClone(BASE_PROGRAMS);
  const words = ["Office", "Viewer", "Treiber", "Toolkit", "Client", "Agent", "Studio", "Runtime", "Helper", "Suite"];
  const makers = ["Contoso AG", "Fabrikam GmbH", "Northwind Ltd.", "Adatum Corp.", "Litware Inc."];
  const many: Program[] = Array.from({ length: 2000 - BASE_PROGRAMS.length }, (_, i) => ({
    name: `${makers[i % makers.length].split(" ")[0]} ${words[i % words.length]} ${Math.floor(i / 10) + 1}`,
    version: `${(i % 9) + 1}.${i % 23}.${i % 7}`,
    publisher: makers[i % makers.length],
    installDate: i % 4 === 0 ? null : `2024-${String((i % 12) + 1).padStart(2, "0")}-${String((i % 28) + 1).padStart(2, "0")}`,
    source: i % 5 === 0 ? "user" : "machine",
    hidden: i % 11 === 0,
  }));
  return [...structuredClone(BASE_PROGRAMS), ...many];
}

// ---- Bericht speichern (im Browser: als Download, damit man die Datei prüfen kann) ----

let lastReport: string | null = null;

export async function reportSave(format: "html" | "txt", fileName: string, content: string): Promise<{ path: string } | null> {
  await delay(200);
  if (params.get("report") === "cancel") return null;
  if (params.get("report") === "full") throw "Der Bericht konnte nicht gespeichert werden: Der Datenträger ist voll.";
  const blob = new Blob([content], { type: format === "html" ? "text/html;charset=utf-8" : "text/plain;charset=utf-8" });
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = fileName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  const dir = params.get("portable") === "1" ? "E:\\Tools\\Sys-Conf-Daten\\Berichte" : "C:\\Users\\muster\\Documents";
  lastReport = `${dir}\\${fileName}`;
  return { path: lastReport };
}

export async function reportOpen(folder: boolean): Promise<void> {
  if (!lastReport) throw "Es wurde noch kein Bericht gespeichert.";
  const { status } = await import("./ui/statusbar");
  status(`Mock: ${folder ? "Ordner" : "Datei"} würde geöffnet: ${lastReport}`, "ok");
}
