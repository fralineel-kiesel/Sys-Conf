// Tests der Infos-Logik (src/infoutil.ts) und der Schweizer Formate (src/format.ts): npm test
import { fmtBytes, fmtDate, fmtDateTime, fmtDuration, fmtMb, fmtMhz, fmtNumber, fmtUptime, fmtWh } from "../src/format.ts";
import {
  activationLabel,
  batteryRating,
  BATTERY_GOOD,
  BATTERY_WORN,
  coresText,
  filterPrograms,
  joinLabel,
  keyboardParts,
  keyboardText,
  memoryTypeOf,
  slotsText,
  sortPrograms,
  SOFTWARE_MAX_ROWS,
  speedText,
  deviceName,
  usageKind,
  usagePercent,
  USAGE_CRIT,
  USAGE_WARN,
  valText,
  valTip,
} from "../src/infoutil.ts";
import type { Cpu, MemModule, Program } from "../src/infotypes.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) { console.log("FAIL", msg, A, "!=", B); process.exitCode = 1; }
  else console.log("ok  ", msg);
};

// ---- de-CH-Formate ----
eq(fmtNumber(1234567.8, 1), "1'234'567.8", "Tausendertrenner ' und Dezimalpunkt");
eq(fmtNumber(999), "999", "unter 1000 ohne Trenner");
eq(fmtNumber(-1500), "-1'500", "negativ");
eq(fmtNumber(-0.04, 1), "0.0", "kein „-0.0“");
eq(fmtBytes(16 * 1024 ** 3), "16 GB", "16 GB RAM");
eq(fmtBytes(512110190592), "477 GB", "512-GB-SSD wie im Explorer");
eq(fmtBytes(15.7 * 1024 ** 3), "15.7 GB", "eine Nachkommastelle unter 100");
eq(fmtBytes(2000398934016), "1.8 TB", "2-TB-Platte");
eq(fmtBytes(0), "0 Bytes", "null");
eq(fmtBytes(Number.NaN), "–", "ungültig");
eq(fmtMb(8192), "8 GB", "Riegel 8 GB");
eq(fmtWh(49200), "49.2 Wh", "Wh mit einer Nachkommastelle");
eq(fmtWh(57000), "57.0 Wh", "auch .0");
eq(fmtMhz(1300), "1.30 GHz", "GHz");
eq(fmtMhz(806), "806 MHz", "MHz");
eq(fmtDate("2026-12-02"), "02.12.2026", "Datum (ISO-Text)");
eq(fmtDate(new Date(2026, 11, 2, 14, 30)), "02.12.2026", "Datum (Date)");
eq(fmtDateTime(new Date(2026, 11, 2, 14, 30)), "02.12.2026, 14:30", "Datum und Uhrzeit");
eq(fmtDate("Unsinn"), "–", "unlesbares Datum");
eq(fmtUptime(3 * 86400 + 4 * 3600 + 59), "3 T 4 Std", "Laufzeit Tage");
eq(fmtUptime(4 * 3600 + 12 * 60), "4 Std 12 Min", "Laufzeit Stunden");
eq(fmtUptime(125), "2 Min", "Laufzeit Minuten");
eq(fmtDuration(3599), "59 Min", "Dauer rundet nie auf 60 Min");
eq(fmtDuration(3900), "1 Std 5 Min", "Restlaufzeit");

// ---- Zustand eines Werts ----
eq(valText({ s: "ok", v: "PF4K2M9X" }), "PF4K2M9X", "Wert vorhanden");
eq(valText({ s: "na", why: "x" }), "nicht verfügbar", "nicht verfügbar");
eq(valText({ s: "empty", raw: "Default string" }), "nicht hinterlegt", "Platzhalter");
eq(valText({ s: "admin" }), "nur mit Adminrechten", "Admin");
eq(valText({ s: "ok", v: "  " }), "nicht verfügbar", "leerer Text nie als leere Zelle");
eq(valText(undefined), "nicht verfügbar", "fehlt ganz");
eq(valTip({ s: "empty", raw: "Default string" }).startsWith("Der Hersteller hat hier nichts eingetragen"), true, "Tooltip Platzhalter");
eq(valTip({ s: "na", why: "Grund" }), "Grund", "Tooltip Grund");

// ---- Einordnungen ----
eq([USAGE_WARN, USAGE_CRIT], [0.9, 0.95], "Schwellen Belegung");
eq(usageKind(0.66), "ok", "66 % ok");
eq(usageKind(0.9), "warn", "90 % gelb");
eq(usageKind(0.949), "warn", "94.9 % gelb");
eq(usageKind(0.95), "err", "95 % rot");
eq(usagePercent(0.9495), 94, "94.95 % wird als 94 % gezeigt (passt zu gelb)");
eq(usagePercent(0.95), 95, "95 % bleibt 95 %");
eq(deviceName("HP", "HP EliteDesk 805 G6"), "HP EliteDesk 805 G6", "Hersteller nicht doppelt");
eq(deviceName("LENOVO", "ThinkPad E14 Gen 5"), "LENOVO ThinkPad E14 Gen 5", "Hersteller davor");
eq(deviceName(undefined, "EQ12"), "EQ12", "ohne Hersteller");
eq([BATTERY_GOOD, BATTERY_WORN], [80, 60], "Schwellen Akku");
eq(batteryRating(87).label, "Gut", "87 % gut");
eq(batteryRating(80).label, "Gut", "80 % gut (Grenze)");
eq(batteryRating(79.9).label, "Verschlissen", "79.9 % verschlissen");
eq(batteryRating(60).label, "Verschlissen", "60 % verschlissen (Grenze)");
eq(batteryRating(45).label, "Stark verschlissen", "45 % stark verschlissen");
eq(activationLabel("activated").kind, "ok", "aktiviert grün");
eq(activationLabel("notification").kind, "err", "Benachrichtigung rot");
eq(activationLabel("xyz").text, "Unbekannt", "unbekannter Code");

// ---- Prozessor und Speicher ----
const cpu = (cores: number, threads: number, p: number | null, e: number | null): Cpu => ({
  name: { s: "ok", v: "x" }, shortName: null, vendor: { s: "ok", v: "Intel" }, cores: { s: "ok", v: cores }, threads: { s: "ok", v: threads },
  pCores: p, eCores: e, baseMhz: { s: "ok", v: 1300 }, l2Kb: { s: "na", why: "" }, l3Kb: { s: "na", why: "" }, virtualization: { s: "ok", v: "on" },
});
eq(coresText(cpu(10, 12, 2, 8)), "10 Kerne (2 P + 8 E), 12 Threads", "Hybrid-CPU (i5-1335U)");
eq(coresText(cpu(4, 4, null, null)), "4 Kerne, 4 Threads", "N100");
eq(coresText(cpu(1, 2, null, null)), "1 Kern, 2 Threads", "Einzahl");
const mod = (size: number, kind: string | null, soldered = false): MemModule => ({
  slot: "x", sizeMb: size, kind, form: null, speed: 4800, configuredSpeed: 3200, manufacturer: { s: "ok", v: "x" }, partNumber: { s: "ok", v: "x" }, soldered,
});
eq(slotsText([mod(16384, "DDR4"), mod(0, null)]), "1 von 2 belegt", "Steckplätze");
eq(slotsText([mod(16384, "LPDDR5", true)]), "fest verbaut, nicht erweiterbar", "verlötet: keine Steckplätze");
eq(slotsText(Array.from({ length: 8 }, () => mod(4096, "LPDDR5X", true))), "fest verbaut, nicht erweiterbar", "8 Kanäle im Prozessorgehäuse (Core Ultra 200V)");
eq(slotsText([mod(16384, "LPDDR5", true), mod(0, null)]), "1 von 2 belegt (1 verlötet)", "leerer Eintrag dabei: unklar → Zählung bleibt");
eq(slotsText([mod(8192, "DDR4", true), mod(8192, "DDR4")]), "2 von 2 belegt (1 verlötet)", "teilweise verlötet");
eq(slotsText([]), null, "keine Riegel bekannt");
eq(memoryTypeOf([mod(8192, "DDR4"), mod(0, null)]), "DDR4", "Speichertyp");
eq(speedText(mod(8192, "DDR5")), "3200 MT/s (max. 4800)", "Takt konfiguriert und maximal");

// ---- Softwareliste: Filter und Sortierung ----
const prog = (name: string, version: string | null, publisher: string | null, date: string | null, hidden = false): Program => ({
  name, version, publisher, installDate: date, source: "machine", hidden,
});
const list = [
  prog("Zoom", "6.2.11", "Zoom Video", "2024-11-05"),
  prog("7-Zip", "23.01", "Igor Pavlov", "2024-01-15"),
  prog("Update (KB5001716)", "1", "Microsoft", "2024-09-12", true),
  prog("Notepad++", "8.6.9", null, null),
  prog("app10", "10.2", "A", "2023-01-01"),
  prog("app9", "9.1", "A", "2023-01-01"),
];
eq(filterPrograms(list, "", false).length, 5, "versteckte standardmässig aus");
eq(filterPrograms(list, "", true).length, 6, "Checkbox zeigt alle");
eq(filterPrograms(list, "IGOR", false).map((p) => p.name), ["7-Zip"], "Filter auf Hersteller, ohne Gross/Klein");
eq(filterPrograms(list, "8.6", false).map((p) => p.name), ["Notepad++"], "Filter auf Version");
eq(filterPrograms(list, "kb500", false).length, 0, "verstecktes Update bleibt beim Filtern versteckt");
eq(sortPrograms(list, "name", "asc").map((p) => p.name).slice(0, 3), ["7-Zip", "app9", "app10"], "Name natürlich sortiert (9 vor 10)");
eq(sortPrograms(list, "name", "desc")[0].name, "Zoom", "absteigend");
eq(sortPrograms(list, "date", "desc").map((p) => p.name)[0], "Zoom", "neueste zuerst");
eq(sortPrograms(list, "date", "asc").at(-1)?.name, "Notepad++", "ohne Datum immer am Ende (auf)");
eq(sortPrograms(list, "date", "desc").at(-1)?.name, "Notepad++", "ohne Datum immer am Ende (ab)");
eq(sortPrograms(list, "publisher", "asc").at(-1)?.name, "Notepad++", "ohne Hersteller am Ende");
eq(sortPrograms([prog("b", "10.2", null, null), prog("a", "9.1", null, null)], "version", "asc").map((p) => p.version), ["9.1", "10.2"], "Versionen numerisch");
eq(SOFTWARE_MAX_ROWS, 500, "Grenze 500 Zeilen");

// --- Etappe 2, Kleinkram: Entra ID und aktives Tastaturlayout ---------------------------
eq(joinLabel("entra"), "Entra ID (Azure AD)", "Entra ID beschriftet");
eq(joinLabel("hybrid"), "Domäne + Entra ID", "Hybrid beschriftet");
eq(joinLabel("domain"), "Domäne", "Domäne bleibt");
const kb = (installed: string[] | null, active: string | null) => ({
  keyboards: installed ? { s: "ok" as const, v: installed } : { s: "na" as const, why: "x" },
  keyboardActive: active ? { s: "ok" as const, v: active } : { s: "na" as const, why: "y" },
});
eq(keyboardParts(kb(["Deutsch (Schweiz)", "Französisch (Schweiz)"], "Französisch (Schweiz)")), { active: "Französisch (Schweiz)", others: ["Deutsch (Schweiz)"] }, "aktives Layout zuerst, Rest dahinter");
eq(keyboardParts(kb(["Deutsch (Schweiz)"], "Englisch (USA)")), { active: "Englisch (USA)", others: ["Deutsch (Schweiz)"] }, "aktives nicht in der Liste");
eq(keyboardParts(kb(["Deutsch (Schweiz)"], null)), { active: null, others: ["Deutsch (Schweiz)"] }, "aktives unbekannt");
eq(keyboardText(kb(["Deutsch (Schweiz)", "Französisch (Schweiz)"], "Deutsch (Schweiz)")), "Deutsch (Schweiz) (aktiv); weitere: Französisch (Schweiz)", "Berichtszeile");
eq(keyboardText(kb(["Deutsch (Schweiz)"], "Deutsch (Schweiz)")), "Deutsch (Schweiz)", "nur ein Layout");
eq(keyboardText(kb(["A", "B"], null)), "A, B", "ohne aktives: Liste wie bisher");
eq(keyboardText(kb(null, null)), "nicht verfügbar", "nichts bekannt");
