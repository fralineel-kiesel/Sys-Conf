// Berichtsabschnitte der Module Infos und Netz (reine Funktionen, getestet in
// scripts/report.test.ts). Sie bekommen fertige Daten und liefern `ReportSection`s –
// das Laden übernimmt src/reportregistry.ts.
//
// NIE im Bericht: öffentliche IP, WLAN-Passwörter/-Schlüssel, Produktschlüssel
// (auch nicht die letzten 5 Zeichen – nur die Lizenzart).
import { fmtBytes, fmtDate, fmtDateTime, fmtDuration, fmtMb, fmtNumber, fmtUptime, fmtWh } from "./format.ts";
import {
  activationLabel,
  baseClockText,
  batteryRating,
  cacheText,
  coresText,
  deviceName,
  diskKindLabel,
  healthLabel,
  joinLabel,
  keyboardText,
  memoryTypeOf,
  ok,
  secureBootLabel,
  slotsText,
  sourceLabel,
  speedText,
  tpmLabel,
  usagePercent,
  valText,
  virtualizationLabel,
  windowsLabel,
} from "./infoutil.ts";
import type { BatteryInfo, DiskHealth, HardwareInfo, Program, StorageInfo, SystemInfo } from "./infotypes";
import type { ReportMeta, ReportSection, ReportTable } from "./report.ts";
import type { AdapterInfo, WindowsVersion } from "./types";

const NA = "nicht verfügbar";

export function systemSection(d: SystemInfo, win: WindowsVersion | null): ReportSection {
  const dev = d.device;
  const w = d.windows;
  const u = d.user;
  const r = d.region;
  const model = valText(dev.model) + (dev.modelCode ? ` (${dev.modelCode})` : "");
  const board = [ok(dev.boardManufacturer), ok(dev.boardModel)].filter(Boolean).join(" ") || valText(dev.boardModel);
  const bios = [ok(dev.biosVendor), ok(dev.biosVersion)].filter(Boolean).join(" ") || valText(dev.biosVersion);
  const biosDate = dev.biosDate.s === "ok" ? ` vom ${fmtDate(dev.biosDate.v)}` : "";
  const uptime = valText(w.uptimeSec, fmtUptime) + (w.fastStartup && w.uptimeSec.s === "ok" ? " (Schnellstart an: Herunterfahren zählt nicht als Neustart)" : "");
  return {
    id: "system",
    title: "System",
    rows: [
      { label: "Hersteller", value: valText(dev.manufacturer) },
      { label: "Modell", value: model },
      { label: "Seriennummer", value: valText(dev.serial) },
      { label: "Gehäusetyp", value: valText(dev.chassis) },
      { label: "Mainboard", value: board },
      { label: "BIOS/UEFI", value: bios + biosDate },
      { label: "Startmodus", value: valText(dev.bootMode) },
      { label: "Secure Boot", value: valText(dev.secureBoot, (v) => secureBootLabel(v).text) },
      { label: "TPM", value: valText(dev.tpm, (t) => tpmLabel(t).text) },
      { label: "Windows", value: win ? windowsLabel(win) : NA },
      { label: "Installiert am", value: valText(w.installDate, fmtDate) },
      { label: "Letzter Neustart", value: valText(w.bootTime, (t) => fmtDateTime(t)) },
      { label: "Laufzeit", value: uptime },
      { label: "Aktivierung", value: valText(w.activation, (v) => activationLabel(v).text) },
      // bewusst nur die Lizenzart – kein Teil des Produktschlüssels im Bericht
      { label: "Lizenzart", value: valText(w.license) },
      { label: "Computername", value: u.computerName },
      { label: "Angemeldeter Benutzer", value: valText(u.userName) },
      { label: "Administrator", value: valText(u.adminMember, (v) => (v ? "Ja" : "Nein (Standardbenutzer)")) },
      { label: u.joinType.s === "ok" ? joinLabel(u.joinType.v) : "Domäne/Arbeitsgruppe", value: u.joinType.s === "ok" && u.joinType.v === "none" ? "–" : valText(u.joinName) },
      { label: "Windows-Sprache", value: valText(r.uiLanguage) },
      { label: "Region (Formate)", value: valText(r.format) },
      { label: "Zeitzone", value: valText(r.timeZone) },
      { label: "Tastatur", value: keyboardText(r) },
    ],
    tables: [],
  };
}

export function hardwareSection(d: HardwareInfo): ReportSection {
  const c = d.cpu;
  const m = d.memory;
  const mods = ok(m.modules);
  const kind = memoryTypeOf(mods);
  const used = ok(m.used);
  const usable = ok(m.usable);
  return {
    id: "hardware",
    title: "Hardware",
    rows: [
      { label: "Prozessor", value: valText(c.name) },
      { label: "Hersteller", value: valText(c.vendor) },
      { label: "Kerne", value: coresText(c) },
      { label: "Basistakt", value: baseClockText(c) },
      { label: "Cache", value: cacheText(c) },
      { label: "Virtualisierung", value: valText(c.virtualization, virtualizationLabel) },
      { label: "Arbeitsspeicher eingebaut", value: valText(m.installed, fmtBytes) + (kind && m.installed.s === "ok" ? ` ${kind}` : "") },
      { label: "Nutzbar", value: valText(m.usable, fmtBytes) },
      { label: "Belegt", value: used !== undefined && usable ? `${fmtBytes(used)} (${fmtNumber((used / usable) * 100)} %)` : valText(m.used) },
      { label: "Steckplätze", value: slotsText(mods) ?? valText(m.modules) },
    ],
    tables: [
      {
        title: "Speicherriegel",
        columns: ["Steckplatz", "Grösse", "Typ", "Takt", "Hersteller", "Teilenummer", "Verlötet"],
        rows: (mods ?? []).map((x) =>
          x.sizeMb > 0
            ? [x.slot, fmtMb(x.sizeMb), [x.kind, x.form].filter(Boolean).join(" ") || NA, speedText(x), valText(x.manufacturer), valText(x.partNumber), x.soldered ? "ja" : "nein"]
            : [x.slot, "leer", "–", "–", "–", "–", "–"],
        ),
        empty: mods ? "Keine Speicherriegel gemeldet." : `Speicherriegel: ${valText(m.modules)}`,
      },
      {
        title: "Grafik",
        columns: ["Adapter", "Treiberversion", "Treiberdatum", "Grafikspeicher", "Hinweis"],
        rows: (ok(d.gpus) ?? []).map((g) => [
          g.name,
          valText(g.driverVersion),
          valText(g.driverDate, fmtDate),
          g.shared ? (ok(g.memory) ? `geteilt (${fmtBytes(ok(g.memory)!)} reserviert)` : "geteilt") : valText(g.memory, fmtBytes),
          g.basicDriver ? "Kein Hersteller-Treiber" : "–",
        ]),
        empty: `Grafik: ${valText(d.gpus)}`,
      },
      {
        title: "Bildschirme",
        columns: ["Bildschirm", "Auflösung", "Frequenz", "Skalierung", "Primär"],
        rows: (ok(d.displays) ?? []).map((x) => [x.name, `${x.width} × ${x.height}`, x.hz ? `${x.hz} Hz` : NA, x.scale ? `${x.scale} %` : NA, x.primary ? "ja" : "nein"]),
        empty: `Bildschirme: ${valText(d.displays)}`,
      },
    ],
  };
}

/** `smart`: SMART-Tabellen je Laufwerk (tempsreport.smartTable) – fehlt, wenn nicht geladen. */
export function drivesSection(d: StorageInfo, health: DiskHealth[] | null, smart: { table: ReportTable | null; note: string | null }[] = []): ReportSection {
  const vols = ok(d.volumes) ?? [];
  return {
    id: "drives",
    title: "Laufwerke",
    rows: [],
    tables: [
      {
        title: "Physische Laufwerke",
        columns: ["Nr.", "Modell", "Typ", "Kapazität", "Seriennummer", "Gesundheit"],
        rows: (ok(d.disks) ?? []).map((x) => [
          String(x.index),
          valText(x.model),
          diskKindLabel(x.kind),
          valText(x.size, fmtBytes),
          valText(x.serial),
          health ? healthLabel(health.find((h) => h.index === x.index)?.health).text : NA,
        ]),
        empty: `Laufwerke: ${valText(d.disks)}`,
      },
      {
        title: "Volumes",
        columns: ["Laufwerk", "Bezeichnung", "Dateisystem", "Grösse", "Frei", "Belegung"],
        rows: vols.map((v) => {
          if (v.kind === "network") return [v.letter, v.remotePath ?? NA, "Netzlaufwerk (nicht abgefragt)", "–", "–", "–"];
          const size = ok(v.size);
          const free = ok(v.free);
          const usage = size && free !== undefined ? `${usagePercent((size - free) / size)} %` : NA;
          return [v.letter + (v.system ? " (System)" : ""), v.label.s === "empty" ? "ohne Namen" : valText(v.label), valText(v.fs), valText(v.size, fmtBytes), valText(v.free, fmtBytes), usage];
        }),
        empty: `Volumes: ${valText(d.volumes)}`,
      },
      ...smart.flatMap((x) => (x.table ? [x.table] : [])),
    ],
    notes: ["Gesundheit laut Windows. Netzlaufwerke werden nicht abgefragt.", ...smart.flatMap((x) => (x.note ? [x.note] : []))],
  };
}

export function batterySection(d: BatteryInfo): ReportSection {
  const list = ok(d.batteries) ?? [];
  const rows = list.flatMap((b, i) => {
    const prefix = list.length > 1 ? `Akku ${i + 1}: ` : "";
    const hl = ok(b.health);
    return [
      { label: `${prefix}Zustand`, value: hl ? `${fmtNumber(hl.percent)} % (${batteryRating(hl.percent).label})` : valText(b.health) },
      { label: `${prefix}Designkapazität`, value: valText(b.designMwh, fmtWh) },
      { label: `${prefix}Voll-Ladekapazität`, value: valText(b.fullMwh, fmtWh) },
      { label: `${prefix}Ladezyklen`, value: b.cycles.s === "ok" ? fmtNumber(b.cycles.v) : "nicht gemeldet" },
      { label: `${prefix}Chemie`, value: valText(b.chemistry) },
      { label: `${prefix}Hersteller`, value: valText(b.manufacturer) },
      { label: `${prefix}Bezeichnung`, value: valText(b.name) },
    ];
  });
  if (!list.length) rows.push({ label: "Akku", value: valText(d.batteries) });
  rows.push(
    { label: "Ladezustand", value: d.chargePct === null ? NA : `${d.chargePct} %` },
    { label: "Netzteil", value: d.acOnline === null ? NA : d.acOnline ? "angeschlossen" : "nicht angeschlossen" },
    { label: "Restlaufzeit", value: d.remainingSec !== null ? `ca. ${fmtDuration(d.remainingSec)}` : d.acOnline ? "– (am Netzteil)" : NA },
  );
  return { id: "battery", title: "Akku", rows, tables: [] };
}

/** Subnetzmaske → /Präfix (nur gültige Masken) */
function prefixOf(mask: string): string {
  const parts = mask.split(".").map(Number);
  if (parts.length !== 4 || parts.some((p) => !(p >= 0 && p <= 255))) return mask;
  const bits = parts.map((p) => p.toString(2).padStart(8, "0")).join("");
  return /^1*0*$/.test(bits) ? `/${bits.indexOf("0") === -1 ? 32 : bits.indexOf("0")}` : mask;
}

/** Netzwerk aus den vorhandenen Adapterdaten (keine neue Abfrage, keine öffentliche IP). */
export function networkSection(adapters: AdapterInfo[]): ReportSection {
  return {
    id: "network",
    title: "Netzwerk",
    rows: [],
    tables: [
      {
        title: "Adapter",
        columns: ["Adapter", "Status", "MAC-Adresse", "IPv4", "Gateway", "DNS-Server", "DHCP"],
        rows: adapters.map((a) => [
          `${a.name}${a.description ? ` (${a.description})` : ""}`,
          a.connected ? "verbunden" : "getrennt",
          a.mac || NA,
          a.ipv4.map((x) => `${x.address} ${prefixOf(x.subnetMask)}`).join(", ") || "–",
          a.gateways.join(", ") || "–",
          a.dnsServers.join(", ") || "–",
          a.dhcpEnabled ? `ja${a.dhcpServer ? ` (${a.dhcpServer})` : ""}` : "nein (statisch)",
        ]),
        empty: "Keine Adapter gefunden.",
      },
    ],
    notes: ["Ohne öffentliche IP und ohne WLAN-Schlüssel."],
  };
}

export function softwareSection(list: Program[]): ReportSection {
  const visible = list.filter((p) => !p.hidden);
  return {
    id: "software",
    title: "Software",
    rows: [{ label: "Installierte Programme", value: String(visible.length) }],
    tables: [
      {
        columns: ["Name", "Version", "Hersteller", "Installiert am", "Quelle"],
        rows: visible.map((p) => [p.name, p.version ?? "–", p.publisher ?? "–", p.installDate ? fmtDate(p.installDate) : "–", sourceLabel(p.source)]),
        empty: "Keine Programme gefunden.",
      },
    ],
    notes: ["Ohne Updates und Systemkomponenten. Microsoft-Store-Apps sind nicht enthalten."],
  };
}

/** Kopf des Berichts aus den System-Daten (fehlt etwas: „nicht verfügbar“). */
export function reportMeta(sys: SystemInfo | undefined, hostname: string, version: string, admin: boolean, now = new Date()): ReportMeta {
  const model = sys ? deviceName(ok(sys.device.manufacturer), ok(sys.device.model)) || valText(sys.device.model) : NA;
  return {
    computerName: hostname || sys?.user.computerName || "PC",
    model,
    serial: sys ? valText(sys.device.serial) : NA,
    createdAt: now,
    version,
    admin,
  };
}
