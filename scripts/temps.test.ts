// Tests des Moduls „Temps“ (src/tempsutil.ts, src/tempsreport.ts): npm test
import { readFileSync } from "node:fs";
import { renderHtml, renderText, type ReportMeta } from "../src/report.ts";
import { smartTable, temperaturesSection } from "../src/tempsreport.ts";
import {
  CPU_GPU_INTERVAL_MS,
  CPU_HOT_C,
  CPU_WARM_C,
  createHistory,
  DRIVE_INTERVAL_MS,
  dueGroups,
  fmtPowerOnHours,
  fmtTb,
  fmtTemp,
  GPU_HOT_C,
  GPU_WARM_C,
  HDD_HOT_C,
  HDD_WARM_C,
  levelKind,
  levelLabel,
  levelOf,
  nvmeRows,
  PAWNIO_COMPANY_HINT,
  PAWNIO_SHARED_HINT,
  pawnioCardRelevant,
  pawnioPhaseText,
  pawnioStateText,
  sparkPath,
  SSD_HOT_C,
  SSD_WARM_C,
  warmestZone,
  ZONE_INTERVAL_MS,
} from "../src/tempsutil.ts";
import type { NvmeHealth, TempsSnapshot } from "../src/temptypes.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) {
    console.log("FAIL", msg, A, "!=", B);
    process.exitCode = 1;
  } else console.log("ok  ", msg);
};
const has = (text: string, part: string, msg: string) => eq(text.includes(part), true, msg);

// --- Schwellen: TS spiegelt temps.rs (zentrale Quelle) -----------------------------------
const rs = readFileSync(new URL("../src-tauri/src/temps.rs", import.meta.url), "utf-8");
const rsConst = (name: string) => Number(new RegExp(`pub const ${name}: f32 = ([\\d.]+);`).exec(rs)?.[1]);
eq(
  [CPU_WARM_C, CPU_HOT_C, GPU_WARM_C, GPU_HOT_C, SSD_WARM_C, SSD_HOT_C, HDD_WARM_C, HDD_HOT_C],
  ["CPU_WARM_C", "CPU_HOT_C", "GPU_WARM_C", "GPU_HOT_C", "SSD_WARM_C", "SSD_HOT_C", "HDD_WARM_C", "HDD_HOT_C"].map(rsConst),
  "Schwellen in tempsutil.ts = temps.rs",
);
eq([CPU_WARM_C, CPU_HOT_C, SSD_WARM_C, SSD_HOT_C, HDD_WARM_C, HDD_HOT_C], [80, 90, 65, 75, 45, 55], "Schwellen wie vorgegeben");

// --- Einordnung und Anzeige ------------------------------------------------------------
eq([levelOf(79.4, 80, 90), levelOf(79.6, 80, 90), levelOf(89.9, 80, 90), levelOf(90, 80, 90)], ["ok", "warm", "hot", "hot"], "gerundet eingeordnet (Farbe passt zur Zahl)");
eq([levelLabel("ok"), levelLabel("warm"), levelLabel("hot")], ["normal", "warm", "heiss"], "Status als Wort (ss statt ß)");
eq([levelKind("ok"), levelKind("warm"), levelKind("hot")], ["ok", "warn", "err"], "Status-Farben grün/gelb/rot");
eq([fmtTemp(47.4), fmtTemp(47.5), fmtTemp(NaN)], ["47 °C", "48 °C", "–"], "°C als ganze Zahl");

// --- Messrhythmus ------------------------------------------------------------------------
eq([CPU_GPU_INTERVAL_MS, ZONE_INTERVAL_MS, DRIVE_INTERVAL_MS], [1000, 2000, 5000], "Intervalle 1 s / 2 s / 5 s");
const all = ["cpu", "gpu", "zones", "drives"] as const;
eq(dueGroups(0, {}, [...all]), ["cpu", "gpu", "zones", "drives"], "erste Runde: alles");
eq(dueGroups(1000, { cpu: 0, gpu: 0, zones: 0, drives: 0 }, [...all]), ["cpu", "gpu"], "nach 1 s: nur CPU + Grafik");
eq(dueGroups(1950, { cpu: 1000, gpu: 1000, zones: 0, drives: 0 }, [...all]), ["cpu", "gpu", "zones"], "nach 2 s (leicht zu früh): Zonen dazu");
eq(dueGroups(5000, { cpu: 4000, gpu: 4000, zones: 4000, drives: 0 }, [...all]), ["cpu", "gpu", "drives"], "nach 5 s: Laufwerke");
eq(dueGroups(1000, { cpu: 0, gpu: 0 }, ["cpu", "gpu"]), ["cpu", "gpu"], "abgeschaltete Gruppen werden nie gemessen");

// --- Verlauf, Min/Max --------------------------------------------------------------------
const hist = createHistory(60_000);
eq([hist.min, hist.max, hist.last], [null, null, null], "leerer Verlauf");
hist.add(0, 50);
hist.add(1000, 55);
hist.add(2000, null); // Lücke
hist.add(3000, 48);
eq([hist.min, hist.max, hist.last], [48, 55, 48], "Min/Max über alle Werte, Lücke zählt nicht");
for (let t = 4000; t <= 120_000; t += 1000) hist.add(t, 60);
eq([hist.min, hist.max], [48, 60], "Min/Max seit dem Öffnen (nicht nur im 60-s-Fenster)");
const win = hist.samples(120_000);
eq(win.length <= 62 && win.length >= 60, true, `Fenster hält nur ~60 s (${win.length} Punkte)`);
eq(win[win.length - 1], { t: 120_000, v: 60 }, "neuester Punkt zuletzt");
const h2 = createHistory(60_000);
h2.add(0, Infinity);
eq([h2.min, h2.last], [null, null], "unendliche Werte zählen nicht");

// --- Sparkline ---------------------------------------------------------------------------
eq(sparkPath([], 0, 100, 20), "", "ohne Werte kein Pfad");
const p = sparkPath(
  [
    { t: 0, v: 40 },
    { t: 30_000, v: 50 },
    { t: 40_000, v: null },
    { t: 60_000, v: 45 },
  ],
  60_000,
  100,
  20,
);
eq(p.match(/M/g)?.length, 2, "Lücke unterbricht die Linie (zwei Teilstücke)");
has(p, "M0.0 ", "ältester Punkt links");
has(p, "M100.0 ", "neuester Punkt rechts");
const flat = sparkPath([{ t: 0, v: 50 }, { t: 1000, v: 50.5 }], 1000, 100, 20);
eq(/ 10\.\d/.test(flat), true, "kleine Schwankung bleibt in der Mitte (mind. 10 °C Spanne)");

// --- SMART-Formate -----------------------------------------------------------------------
eq(fmtPowerOnHours(5), "5 h", "unter einem Tag nur Stunden");
eq(fmtPowerOnHours(24), "24 h (1 Tag)", "ein Tag (Einzahl)");
eq(fmtPowerOnHours(1234), "1'234 h (51 Tage)", "Tage mit Tausendertrenner");
eq(fmtPowerOnHours(8766), "8'766 h (1 Jahr)", "genau ein Jahr");
eq(fmtPowerOnHours(13_500), "13'500 h (1 Jahr 6 Monate)", "Jahre und Monate");
eq(fmtPowerOnHours(31_870), "31'870 h (3 Jahre 7 Monate)", "mehrere Jahre");
eq(fmtPowerOnHours(-1), "–", "Unsinn → Strich");
eq([fmtTb(31_200_000_000_000), fmtTb(400_000_000_000), fmtTb(0)], ["31.2 TB", "0.4 TB", "0.0 TB"], "TB mit einer Nachkommastelle (de-CH)");

const nvme: NvmeHealth = {
  criticalWarning: 0,
  criticalWarnings: [],
  temperatureC: 41,
  availableSpare: 100,
  spareThreshold: 10,
  percentageUsed: 7,
  dataReadBytes: 48_900_000_000_000,
  dataWrittenBytes: 31_200_000_000_000,
  powerCycles: 1432,
  powerOnHours: 2975,
  unsafeShutdowns: 61,
  mediaErrors: 0,
};
const rows = nvmeRows(nvme);
const row = (label: string) => rows.find((r) => r.label === label);
eq(row("Verschleiss"), { label: "Verschleiss", value: "7 % verbraucht" }, "Verschleiss „x % verbraucht“");
eq(row("Reserve")?.value, "100 % (Grenzwert 10 %)", "Reserve mit Grenzwert");
eq(row("Betriebsstunden")?.value, "2'975 h (123 Tage)", "Betriebsstunden");
eq(row("Kritische Warnung")?.value, "nein", "keine kritische Warnung");
const bad = nvmeRows({ ...nvme, criticalWarning: 1, criticalWarnings: ["Reserve unter dem Grenzwert"], availableSpare: 8, percentageUsed: 103, powerOnHours: null });
const badRow = (label: string) => bad.find((r) => r.label === label);
eq([badRow("Kritische Warnung")?.value, badRow("Kritische Warnung")?.kind], ["ja – Reserve unter dem Grenzwert", "err"], "kritische Warnung rot mit Text");
eq(badRow("Reserve")?.kind, "err", "Reserve unter Grenzwert rot");
eq(badRow("Verschleiss")?.kind, "warn", "über 100 % verbraucht gelb");
eq(badRow("Betriebsstunden")?.value, "nicht verfügbar", "fehlender Wert → nicht verfügbar");

// --- Berichtsabschnitt „Temperaturen“ ------------------------------------------------------
const snap: TempsSnapshot = {
  cpu: {
    name: { s: "ok", v: "Intel Core i5" },
    vendor: "intel",
    load: { s: "ok", v: 10 },
    clockMhz: { s: "ok", v: 2000 },
    temp: { s: "na", why: "Die CPU-Temperatur stellt Windows nicht von sich aus bereit." },
    tempLabel: null,
    tempNote: null,
    needsDriver: true,
  },
  gpus: {
    s: "ok",
    v: [
      {
        name: "Radeon <RX> & Co",
        vendor: "amd",
        source: "windows",
        integrated: false,
        basicDriver: false,
        temp: { s: "ok", v: { value: 85.4, limits: { warm: 80, hot: 90, source: "default" }, level: "warm" } },
        fanPercent: { s: "na", why: "x" },
        fanRpm: { s: "ok", v: 1500 },
        clockMhz: { s: "na", why: "x" },
        load: { s: "na", why: "x" },
        powerW: { s: "na", why: "x" },
      },
    ],
  },
  drives: {
    s: "ok",
    v: [
      { index: 0, model: { s: "ok", v: "SAMSUNG MZVL2512" }, kind: "nvme-ssd", temp: { s: "ok", v: { value: 41, limits: { warm: 82, hot: 85, source: "device" }, level: "ok" } } },
      { index: 1, model: { s: "ok", v: "USB-Stick" }, kind: "usb", temp: { s: "na", why: "USB-Laufwerke geben diese Werte meist nicht an Windows weiter." } },
    ],
  },
  zones: { s: "ok", v: [{ name: "_TZ.TZ00", value: 48.2 }] },
};
const stats = { "gpu:0:Radeon <RX> & Co": { min: 80, max: 88 } };
const sec = temperaturesSection(snap, stats, { since: new Date(2026, 11, 3, 9, 15).getTime(), until: null });
eq([sec.id, sec.title], ["temps", "Temperaturen"], "Abschnitt temps/Temperaturen");
const t = sec.tables[0];
eq(t.columns, ["Sensor", "Temperatur", "Status", "Min", "Max", "Quelle"], "Spalten");
eq(t.rows[0].slice(0, 3), ["Prozessor", "nicht verfügbar", "–"], "CPU ohne Treiber: nicht verfügbar");
eq(t.rows[1].slice(1, 5), ["85 °C", "warm", "80 °C", "88 °C"], "GPU mit Status und Min/Max");
eq(t.rows[2][5], "Laufwerk (eigene Schwellen)", "Quelle: Geräteschwellen");
eq(t.rows[4].slice(0, 3), ["ACPI-Zone _TZ.TZ00", "48 °C", "ohne Bewertung"], "ACPI-Zone ohne Bewertung");
const notes = (sec.notes ?? []).join("\n");
has(notes, "PawnIO", "Hinweis: warum die CPU-Temperatur fehlt");
has(notes, "Laufwerk 1: USB-Laufwerke", "Hinweis: warum das USB-Laufwerk fehlt");
has(notes, "Mainboard-Lüfter", "Hinweis: Lüfter");
has(notes, "seit dem Öffnen der Seite Temps (03.12.2026, 09:15)", "Zeitraum für Min/Max");
const noSession = temperaturesSection(snap, {}, null);
has((noSession.notes ?? []).join(" "), "nicht erfasst", "ohne offene Seite: Min/Max nicht erfasst");
eq(noSession.tables[0].rows[1].slice(3, 5), ["–", "–"], "ohne Seite: Min/Max leer");

const meta: ReportMeta = { computerName: "PC-1", model: "Test", serial: "X", createdAt: new Date(2026, 11, 3, 10, 0), version: "0.3.0", admin: false };
const html = renderHtml(meta, [sec]);
has(html, "Radeon &lt;RX&gt; &amp; Co", "HTML escaped (Gerätenamen)");
eq(html.includes("<RX>"), false, "kein rohes HTML aus Sensornamen");
has(renderText(meta, [sec]), "Temperaturen", "Text-Bericht enthält den Abschnitt");

// --- SMART im Abschnitt „Laufwerke“ ----------------------------------------------------------
const smartOk = smartTable(0, "SAMSUNG", { s: "ok", v: { protocol: "nvme", nvme, ata: null, marks: [] } });
eq(smartOk.table?.columns, ["Angabe", "Wert"], "NVMe: Angabe/Wert");
eq(smartOk.note, null, "ohne Markierungen kein Hinweis");
const smartNa = smartTable(1, "USB", { s: "na", why: "USB-Laufwerke geben diese Werte meist nicht an Windows weiter." });
eq([smartNa.table, smartNa.note], [null, "SMART – Laufwerk 1 (USB): nicht verfügbar – USB-Laufwerke geben diese Werte meist nicht an Windows weiter."], "nicht verfügbar mit Grund");
const smartAdmin = smartTable(2, "HDD", { s: "admin" });
has(smartAdmin.note ?? "", "nur mit Adminrechten", "Adminrechte nötig");
const ata = smartTable(3, "WDC", {
  s: "ok",
  v: {
    protocol: "ata",
    nvme: null,
    ata: [
      { id: 5, name: "Neu zugewiesene Sektoren", current: 97, worst: 97, raw: 24, value: 24, unit: "", mark: "warn" },
      { id: 9, name: "Betriebsstunden", current: 50, worst: 50, raw: 41230, value: 41230, unit: "h", mark: null },
      { id: 177, name: "Verschleiss", current: 98, worst: 98, raw: 123456, value: null, unit: "", mark: null },
    ],
    marks: [{ level: "warn", text: "24 Sektoren wurden bereits ersetzt (neu zugewiesen)." }],
  },
});
eq(ata.table?.rows, [
  ["5", "Neu zugewiesene Sektoren", "24", "gelb"],
  ["9", "Betriebsstunden", "41'230 h (4 Jahre 8 Monate)", "–"],
  ["177", "Verschleiss", "123'456 (roh, herstellerabhängig)", "–"],
], "ATA-Tabelle mit Rohwerten und Markierung");
has(ata.note ?? "", "24 Sektoren", "Markierung als Hinweis");

eq(warmestZone([{ value: 30 }, { value: 48 }, { value: 41 }]), { value: 48 }, "wärmste Zone");
eq(warmestZone([]), null, "keine Zone");

// ---- PawnIO ----
eq(pawnioCardRelevant("missing"), false, "PawnIO-Karte: nicht installiert → Prozessor-Karte erklärt es");
eq(pawnioCardRelevant("ready"), false, "PawnIO-Karte: bereit → keine Karte");
eq(["busy", "reboot", "error"].map((s) => pawnioCardRelevant(s as "busy")), [true, true, true], "PawnIO-Karte bei Problemen");
eq(pawnioCardRelevant("admin"), false, "PawnIO-Karte: Adminrechte zeigt schon die Prozessor-Karte");
eq(pawnioStateText("ready"), { kind: "ok", text: "Bereit" }, "Zustand bereit");
eq(pawnioStateText("missing").kind, "off", "Zustand nicht installiert");
eq(pawnioStateText("error").kind, "err", "Zustand Fehler");
eq(pawnioPhaseText({ phase: "download", done: 1_700_000, total: 3_400_000 }), { text: "Wird heruntergeladen … 1.7 von 3.4 MB", fraction: 0.5 }, "Download mit Grösse");
eq(pawnioPhaseText({ phase: "download", done: 500_000, total: null }).fraction, null, "Download ohne Grösse");
eq(pawnioPhaseText({ phase: "download", done: 9, total: 3 }).fraction, 1, "Anteil höchstens 1");
has(pawnioPhaseText({ phase: "verify", done: 0, total: null }).text, "Signatur", "Prüfen");
has(pawnioPhaseText({ phase: "install", done: 0, total: null }).text, "Windows", "UAC-Hinweis");
has(PAWNIO_SHARED_HINT, "FanControl", "Hinweis andere Programme (Vorgabe)");
eq(PAWNIO_COMPANY_HINT, "Auf Firmen-PCs vorher mit der IT abklären.", "Firmen-PC-Hinweis (Vorgabe)");
for (const t of [PAWNIO_SHARED_HINT, PAWNIO_COMPANY_HINT, pawnioPhaseText({ phase: "verify", done: 0, total: null }).text]) {
  eq(t.includes("ß"), false, `Schweizer Rechtschreibung: ${t.slice(0, 20)}`);
}
