// Tests des Moduls „Checks“ (src/checksutil.ts): npm test
// Die Bewertungen selbst (Schwellen, Supporttabelle, Update-Filter, Abstürze, Windows-11-CPU,
// Kühlungs-Bewertung, Abbruchbedingungen, gerätegebundenes Ergebnis, unbekannte Öffnen-IDs)
// testet cargo test in src-tauri/src/checks/. Hier: Zählen, Sortieren, Übersicht, Bericht und
// dass TS und Rust dieselben Konstanten/IDs verwenden.
import { readdirSync, readFileSync } from "node:fs";
import {
  checksSection,
  COOLING_BASELINE_S,
  COOLING_COOLDOWN_S,
  COOLING_END_TEXT,
  COOLING_MINUTES,
  countable,
  coolingRows,
  fmtC,
  fmtRemaining,
  GROUPS,
  OPEN_LABEL,
  overallStatus,
  PARALLEL_JOBS,
  progressText,
  sortFindings,
  splitGroup,
  STATUS_LABEL,
  statusKind,
  summarize,
  summaryText,
  topFindings,
  VERDICT_ID,
  win11Parts,
} from "../src/checksutil.ts";
import type { CheckRun, CoolingResult, Finding } from "../src/checktypes.ts";
import { BATTERY_GOOD, BATTERY_WORN, USAGE_WARN } from "../src/infoutil.ts";
import { renderHtml, renderText, type ReportMeta } from "../src/report.ts";
import { CPU_HOT_C } from "../src/tempsutil.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) {
    console.log("FAIL", msg, A, "!=", B);
    process.exitCode = 1;
  } else console.log("ok  ", msg);
};
const has = (text: string, part: string, msg: string) => eq(text.includes(part), true, msg);

const read = (p: string) => readFileSync(new URL(p, import.meta.url), "utf-8");

function f(id: string, group: Finding["group"], status: Finding["status"], extra: Partial<Finding> = {}): Finding {
  return { id, group, title: id, status, value: "v", explain: "e", steps: [], open: null, admin: false, details: [], ...extra };
}

// --- Zusammenfassung ----------------------------------------------------------------
const list: Finding[] = [
  f("a", "hardware", "good"),
  f("b", "hardware", "hint"),
  f("c", "windows", "problem"),
  f("d", "security", "unknown"),
  f("e", "security", "good"),
  f(VERDICT_ID, "win11", "problem"),
  f("win11-cpu", "win11", "problem"),
  f("win11-tpm", "win11", "good"),
];
eq(summarize(list, false), { problem: 2, hint: 1, good: 2, unknown: 1 }, "Windows 10: Windows-11-Bereitschaft zählt als EIN Eintrag (Urteil)");
eq(summarize(list, true), { problem: 1, hint: 1, good: 2, unknown: 1 }, "Windows 11: Hardware-Anforderungen zählen nicht");
eq(countable(list, false).filter((x) => x.group === "win11").map((x) => x.id), [VERDICT_ID], "nur das Urteil zählt");
eq(summarize([f("x", "hardware", "unknown")], false).good, 0, "„nicht prüfbar“ zählt nie als „in Ordnung“");
eq(summaryText({ problem: 1, hint: 1, good: 12, unknown: 1 }), "1 Problem · 1 Hinweis · 12 in Ordnung · 1 nicht prüfbar", "Text Einzahl");
eq(summaryText({ problem: 2, hint: 0, good: 0, unknown: 3 }), "2 Probleme · 0 Hinweise · 0 in Ordnung · 3 nicht prüfbar", "Text Mehrzahl/Null");
eq(
  [overallStatus({ problem: 1, hint: 1, good: 1, unknown: 1 }), overallStatus({ problem: 0, hint: 1, good: 1, unknown: 1 }), overallStatus({ problem: 0, hint: 0, good: 1, unknown: 1 }), overallStatus({ problem: 0, hint: 0, good: 0, unknown: 2 })],
  ["problem", "hint", "good", "unknown"],
  "Gesamtzustand rot vor gelb vor grün; nur graue → grau",
);
eq([statusKind("good"), statusKind("hint"), statusKind("problem"), statusKind("unknown")], ["ok", "warn", "err", "off"], "Farben grün/gelb/rot/grau");
eq(Object.values(STATUS_LABEL), ["in Ordnung", "Hinweis", "Problem", "nicht prüfbar"], "Status immer auch als Wort");

// --- Sortieren und Einklappen --------------------------------------------------------
eq(sortFindings(list.slice(0, 5)).map((x) => x.id), ["c", "b", "d", "a", "e"], "Problem → Hinweis → nicht prüfbar → in Ordnung, sonst Reihenfolge des Backends");
const split = splitGroup(list.slice(0, 5));
eq([split.shown.map((x) => x.id), split.collapsed.map((x) => x.id)], [["c", "b", "d"], ["a", "e"]], "Unauffälliges eingeklappt, „nicht prüfbar“ bleibt sichtbar");
eq(win11Parts(list.slice(5)).verdict?.id, VERDICT_ID, "Windows 11: Urteil getrennt");
eq(win11Parts(list.slice(5)).criteria.length, 2, "Windows 11: Kriterien");

// --- Übersicht -------------------------------------------------------------------------
const many = [f("h1", "hardware", "hint"), f("p1", "windows", "problem"), f("h2", "security", "hint"), f("p2", "security", "problem"), f("g", "hardware", "good"), f("win11-cpu", "win11", "problem")];
eq(topFindings(many, false).map((x) => x.id), ["p1", "p2", "h1"], "höchstens 3, Probleme vor Hinweisen");
eq(topFindings(many, true, 10).some((x) => x.group === "win11"), false, "Kriterien von Windows 11 nie in der Übersicht");
eq(topFindings([f("g", "hardware", "good"), f("u", "hardware", "unknown")], false), [], "nichts Auffälliges → leer");
eq(progressText(5, 19), "5 von 19 Prüfungen", "Fortschritt");
eq(PARALLEL_JOBS >= 1 && PARALLEL_JOBS <= 4, true, "Parallelität begrenzt");

// --- Kühlungs-Check: Anzeige ------------------------------------------------------------
eq([fmtRemaining(0), fmtRemaining(999), fmtRemaining(60_000), fmtRemaining(65_001), fmtRemaining(-5)], ["0:00", "0:01", "1:00", "1:06", "0:00"], "Restzeit m:ss (aufgerundet, nie negativ)");
eq([fmtC(81.4), fmtC(null), fmtC(NaN)], ["81 °C", "–", "–"], "°C ganzzahlig, fehlend → –");
const cool: CoolingResult = {
  at: 1_796_000_000,
  minutes: 5,
  vendor: "intel",
  status: "hint",
  verdict: "Kühlung am Limit",
  explain: "Zeitweise gedrosselt.",
  steps: ["Lüftungsschlitze prüfen."],
  end: "done",
  baseline: 45,
  max: 93.6,
  meanLoad: 90,
  clockStart: 3400,
  clockEnd: 2100,
  afterCooldown: 60,
  throttleShare: 0.224,
  limit: 98,
  onBattery: true,
};
const rows = coolingRows(cool);
eq(rows.find((r) => r.label === "Höchstwert unter Last")?.value, "94 °C", "Höchstwert");
eq(rows.find((r) => r.label === "Drosselung")?.value, "in 22 % der Messungen", "Drosselung in Prozent (nur Intel)");
eq(coolingRows({ ...cool, throttleShare: null }).some((r) => r.label === "Drosselung"), false, "AMD: keine Drosselungszeile");
has(rows.find((r) => r.label === "Stromversorgung")?.value ?? "", "Akku", "Akkubetrieb vermerkt");
eq(Object.keys(COOLING_END_TEXT).length, 8, "Text für jedes Ende");

// --- Bericht ------------------------------------------------------------------------------
const meta: ReportMeta = { computerName: "PC-1", model: "Test", serial: "X", createdAt: new Date(2026, 11, 3, 14, 30), version: "0.4.0", admin: false };
const never = checksSection(null, null, true);
eq(never.rows[0], { label: "Ergebnis", value: "Noch nicht geprüft" }, "nie geprüft: so gesagt");
has((never.notes ?? []).join(" "), "startet keine Prüfung", "Bericht startet nie eine Prüfung");
has((never.notes ?? []).join(" "), "Kühlungs-Check: noch nie", "Kühlungs-Check nie durchgeführt");
const run: CheckRun = {
  at: 1_796_300_000,
  durationSec: 14,
  admin: false,
  findings: [
    f("free-space", "hardware", "hint", { title: "Freier Platz <C:>", value: "9 %", steps: ["Aufräumen & <b>löschen</b>"], open: "storagesense" }),
    f("battery", "hardware", "good", { title: "Akku", steps: ["nie anzeigen"] }),
    f(VERDICT_ID, "win11", "good", { title: "Hardware-Anforderungen" }),
    f("win11-cpu", "win11", "good", { title: "Prozessor" }),
  ],
};
const sec = checksSection(run, cool, true);
eq(sec.id, "checks", "Abschnitt-ID");
eq(sec.title, "Prüfungen", "Abschnitt-Titel");
eq(sec.rows.find((r) => r.label === "Ergebnis")?.value, "0 Probleme · 1 Hinweis · 1 in Ordnung · 0 nicht prüfbar", "Zusammenfassung im Bericht (Win 11 ohne Bereitschaft)");
has(sec.rows.find((r) => r.label === "Geprüft am")?.value ?? "", ".20", "Datum de-CH (TT.MM.JJJJ)");
eq(sec.rows.some((r) => r.label === "Adminrechte"), true, "ohne Adminrechte vermerkt");
eq(sec.tables.map((t) => t.title), ["Hardware-Zustand", "Hardware-Anforderungen von Windows 11 (zur Information)", "Kühlungs-Check"], "Tabellen pro Gruppe + Kühlung");
const hw = sec.tables[0];
eq(hw.rows[0][0], "Hinweis", "Status als Wort");
has(hw.rows[0][3], "Was tun: Aufräumen", "Was tun im Bericht");
eq(hw.rows[1][3].includes("nie anzeigen"), false, "bei „in Ordnung“ kein Was tun");
const html = renderHtml(meta, [sec]);
eq(html.includes("<b>löschen</b>") || html.includes("<C:>"), false, "HTML escaped");
has(html, "&lt;C:&gt;", "Sonderzeichen als Entitäten");
eq(/<script|https?:\/\//i.test(html.replace(/<!--[\s\S]*?-->/g, "")), false, "HTML ohne Skripte und externe Ressourcen");
has(renderText(meta, [sec]), "Kühlung am Limit", "Text-Bericht mit Kühlungs-Check");
has(checksSection(run, null, false).tables[1].title ?? "", "Windows-11-Bereitschaft", "Windows 10: Gruppe Windows-11-Bereitschaft");

// --- TS = Rust: IDs und Konstanten -------------------------------------------------------
const openRs = read("../src-tauri/src/checks/open.rs");
const targets = [...openRs.matchAll(/id: "(\w+)", label: "([^"]+)"/g)].map((m) => [m[1], m[2]]);
eq(targets.length > 10, true, "Öffnen-Ziele in open.rs gefunden");
eq(Object.entries(OPEN_LABEL), targets, "jede Öffnen-ID hat denselben Text wie im Backend");
const modRs = read("../src-tauri/src/checks/mod.rs");
eq(GROUPS.map((g) => g.id), JSON.parse(/pub const GROUPS: &\[&str\] = &(\[[^\]]+\]);/.exec(modRs)![1]), "Gruppen wie im Backend");
const hwRs = read("../src-tauri/src/checks/hardware.rs");
const rsNum = (src: string, name: string) => Number(new RegExp(`pub const ${name}: \\w+ = ([\\d.]+);`).exec(src)?.[1]);
eq([rsNum(hwRs, "BATTERY_GOOD"), rsNum(hwRs, "BATTERY_WORN"), rsNum(hwRs, "MEMORY_USAGE_HINT")], [BATTERY_GOOD, BATTERY_WORN, USAGE_WARN], "Akku-/Speicher-Schwellen = infoutil.ts (Etappe 1)");
const coolRs = read("../src-tauri/src/checks/cooling.rs");
eq([rsNum(coolRs, "BASELINE_SECS"), rsNum(coolRs, "COOLDOWN_SECS")], [COOLING_BASELINE_S, COOLING_COOLDOWN_S], "Phasen wie cooling.rs");
eq(JSON.parse(/pub const DURATIONS_MIN: \[u32; 3\] = (\[[^\]]+\]);/.exec(coolRs)![1]), [...COOLING_MINUTES], "Dauern 1/3/5 wie cooling.rs");
has(coolRs, "pub const GOOD_MAX_C: f32 = crate::temps::CPU_HOT_C;", "Kühlung „gut“ unter der CPU-Schwelle aus temps.rs");
eq(CPU_HOT_C, 90, "CPU-Schwelle 90 °C");

// --- Schweizer Rechtschreibung in allen neuen Texten ----------------------------------------
const files = [
  "../src/checksutil.ts",
  "../src/checkstore.ts",
  "../src/mock-checks.ts",
  "../src/views/checks.ts",
  ...readdirSync(new URL("../src/views/checks/", import.meta.url)).map((n) => `../src/views/checks/${n}`),
  ...readdirSync(new URL("../src-tauri/src/checks/", import.meta.url)).map((n) => `../src-tauri/src/checks/${n}`),
];
for (const p of files) eq(read(p).includes("ß"), false, `ss statt ß: ${p.replace("../", "")}`);
