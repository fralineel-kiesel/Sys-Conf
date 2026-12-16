// Tests des Moduls „Leistung“ (src/perfutil.ts): npm test
// Whitelist, Planer, Modus-Tabellen/-Erkennung, Snapshot/Verlauf, StartupApproved und das
// Ausführen testet cargo test in src-tauri/src/perf/. Hier: Zeilen, Vormerken, Texte, Bericht
// und dass TS, Mock und Rust dieselben Konstanten verwenden.
import { readdirSync, readFileSync } from "node:fs";
import {
  applyMode,
  fmtStamp,
  MAX_HISTORY,
  MODE_LABEL,
  modeStillPending,
  mergeOutcomes,
  outcomeSummary,
  pendingCount,
  pendingText,
  perfSection,
  planRequest,
  prunePending,
  restoreRequest,
  rowsOf,
  sameValue,
  setPending,
  shortPath,
  startupSummary,
  timeoutText,
  undoLabel,
  visualSummary,
} from "../src/perfutil.ts";
import type { ModeInfo, OutcomeRow, PerfState, PerfValue, SettingState, StartupEntry } from "../src/perftypes.ts";
import { renderHtml, renderText, type ReportMeta } from "../src/report.ts";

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

const T: PerfValue = { k: "bool", v: true };
const F: PerfValue = { k: "bool", v: false };
const UNSET: PerfValue = { k: "unset" };

function s(id: string, effective: PerfValue | null, extra: Partial<SettingState> = {}): SettingState {
  return {
    id,
    group: id.startsWith("power") ? "power" : id.startsWith("extras") ? "extras" : id.startsWith("startup") ? "startup" : "visual",
    label: id,
    help: "",
    kind: "toggle",
    value: effective,
    effective,
    avail: "ok",
    why: "",
    admin: false,
    relogin: false,
    win11Only: false,
    unsettable: true,
    options: [],
    uiGroup: null,
    ...extra,
  };
}

// --- Werte ---------------------------------------------------------------------------------------
eq(sameValue(T, { k: "bool", v: true }), true, "gleiche Werte");
eq(sameValue(T, F), false, "an ≠ aus");
eq(sameValue(UNSET, { k: "unset" }), true, "nicht gesetzt = nicht gesetzt");
eq(sameValue({ k: "num", v: 1 }, { k: "bool", v: true }), false, "Typ zählt");
eq(sameValue(null, null), false, "unbekannt ist nie gleich");
eq([0, 60, 1800, 3600, 10800, 5400, 240].map(timeoutText), ["nie", "1 Min", "30 Min", "1 Std", "3 Std", "1 Std 30 Min", "4 Min"], "Zeitlimit-Texte wie power::timeout_text");

// --- Zeilen ---------------------------------------------------------------------------------------
const sugg = (n: string, v: PerfValue, extra: Partial<SettingState> = {}) => s(`extras.suggested.${n}`, v, { uiGroup: "extras.suggested", label: "Vorgeschlagene Inhalte", ...extra });
const settings: SettingState[] = [
  s("visual.dropshadow", T),
  s("visual.minmax", T),
  s("visual.transparency", T, { value: UNSET }),
  s("visual.fontsmoothing", T, { kind: "info", avail: "readonly" }),
  sugg("1", T),
  sugg("2", T),
  sugg("3", T),
  s("extras.gamemode", T),
  s("power.faststart", T, { avail: "admin", admin: true }),
];
const ex = rowsOf(settings, "extras");
eq(ex.length, 2, "drei Registry-Werte = eine Zeile");
eq(ex[0].ids.length, 3, "Zeile kennt alle IDs");
eq(rowsOf([sugg("1", T), sugg("2", F)], "extras")[0].mixed, true, "uneinheitlich erkannt");
eq(rowsOf([sugg("1", T), sugg("2", T, { avail: "policy", why: "Richtlinie" })], "extras")[0].avail, "policy", "gesperrt schlägt änderbar");
eq(rowsOf(settings, "visual").find((r) => r.key === "visual.transparency")?.unset, true, "nicht gesetzt erkannt");

// --- Vormerken -------------------------------------------------------------------------------------
let p = setPending(new Map(), settings, ["visual.dropshadow"], F);
eq(p.size, 1, "Wert vorgemerkt");
p = setPending(p, settings, ["visual.dropshadow"], T);
eq(p.size, 0, "zurück auf den Ist-Zustand = nichts mehr vorgemerkt");
p = setPending(new Map(), settings, ["visual.transparency"], T);
eq(p.size, 0, "nicht gesetzt (Standard an) + an = nichts zu tun");
p = setPending(new Map(), settings, ex[0].ids, F);
eq([p.size, pendingCount(p, settings), pendingText(pendingCount(p, settings))], [3, 1, "1 Änderung vorgemerkt"], "Zeile mit drei Werten zählt einmal");
eq(pendingText(3), "3 Änderungen vorgemerkt", "Mehrzahl");

const perfMode: ModeInfo = {
  id: "performance",
  label: "Leistung",
  summary: "",
  notes: [],
  targets: [
    { id: "visual.dropshadow", value: F },
    { id: "visual.minmax", value: F },
    { id: "visual.transparency", value: F },
    { id: "power.faststart", value: F }, // hier nur für den Test: Admin-Zeilen werden mit vorgemerkt
    { id: "gibts.nicht", value: F },
  ],
};
p = applyMode(new Map(), settings, perfMode);
eq([...p.keys()].sort(), ["power.faststart", "visual.dropshadow", "visual.minmax", "visual.transparency"], "Modus merkt nur vor, was abweicht (und es gibt)");
eq(modeStillPending(p, settings, perfMode), true, "Modus vollständig vorgemerkt");
eq(modeStillPending(setPending(p, settings, ["visual.minmax"], T), settings, perfMode), false, "Einzelschalter danach verändert → kein reiner Modus mehr");
const locked = settings.map((x) => (x.id === "visual.minmax" ? { ...x, avail: "policy" as const } : x));
eq(applyMode(new Map(), locked, perfMode).has("visual.minmax"), false, "gesperrte Einstellung wird nicht vorgemerkt");
eq(planRequest(p, "performance").mode, "performance", "Plan-Anfrage mit Modus");
eq(planRequest(p, null).changes.length, 4, "nur IDs und Werte");
eq(restoreRequest("1790000000-0001"), { changes: [], mode: null, restore: "1790000000-0001" }, "Wiederherstellen schickt nur die Snapshot-ID");
const after = settings.map((x) => (x.id === "visual.dropshadow" ? { ...x, effective: F, value: F } : x));
eq([...prunePending(p, after).keys()].includes("visual.dropshadow"), false, "schon umgesetzte Vormerkung fällt weg");

// --- Autostart -------------------------------------------------------------------------------------
const e = (name: string, enabled: boolean | null, extra: Partial<StartupEntry> = {}): StartupEntry => ({
  id: `startup:hkcu:${name}`,
  name,
  command: `"C:\\Programme\\${name}.exe" --token=geheim`,
  path: `C:\\Programme\\${name}.exe`,
  publisher: "Firma <AG>",
  source: "hkcu",
  sourceLabel: "Benutzer",
  enabled,
  fileMissing: false,
  protected: null,
  raw: UNSET,
  ...extra,
});
eq(startupSummary([e("a", true), e("b", false), e("c", true)]), "2 eingeschaltet · 1 ausgeschaltet", "Zusammenfassung");
eq(startupSummary([e("a", null)]), "0 eingeschaltet · 0 ausgeschaltet · 1 unklar", "unklar mitgezählt");
const long = "C:\\Users\\muster\\AppData\\Local\\Programs\\Vendor\\Product\\Version 12\\bin\\helper.exe";
eq(shortPath(long, 40).length, 40, "Pfad gekürzt");
eq(shortPath(long, 40).endsWith("helper.exe"), true, "Dateiname bleibt sichtbar");
eq(shortPath("C:\\a.exe"), "C:\\a.exe", "kurz bleibt");

// --- Verlauf, Ergebnis --------------------------------------------------------------------------------
const at = new Date(2026, 11, 7, 8, 41).getTime() / 1000;
eq(fmtStamp(at), "07.12., 08:41", "Zeitstempel de-CH");
eq(undoLabel({ entries: [{ id: "x", at, label: "Modus Leistung angewendet", items: 40 }], hiddenForeign: 0, notice: null }), "Rückgängig: Modus Leistung vom 07.12., 08:41", "Knopf im Kopf");
eq(undoLabel({ entries: [], hiddenForeign: 3, notice: null }), null, "ohne eigenen Verlauf kein Rückgängig (fremde zählen nie)");
const orow = (id: string, result: OutcomeRow["result"], uiGroup: string | null = null): OutcomeRow => ({ id, label: id, group: "visual", result, reason: result === "skipped" ? "Braucht Adminrechte." : "", fromText: "an", toText: "aus", needsAdmin: result === "skipped", relogin: false, uiGroup });
const rows = [orow("a", "changed"), orow("b", "same"), orow("c", "skipped"), orow("d", "failed"), orow("e1", "changed", "g"), orow("e2", "failed", "g")];
eq(mergeOutcomes(rows).length, 5, "Werte einer Zeile zusammengefasst");
eq(mergeOutcomes(rows).find((r) => r.uiGroup === "g")?.result, "failed", "das Schlechteste zählt");
eq(outcomeSummary({ rows }), "1 geändert · 1 unverändert · 1 übersprungen · 2 fehlgeschlagen", "Ergebnis-Zusammenfassung");
eq(outcomeSummary({ rows: [orow("a", "changed")] }), "1 geändert", "nur, was vorkommt");

// --- Zusammenfassungen ------------------------------------------------------------------------------
eq(visualSummary([s("visual.dropshadow", T), s("visual.minmax", T)]), "alle an (Windows-Standard)", "Effekte alle an");
eq(visualSummary([s("visual.dropshadow", F), s("visual.minmax", T), s("visual.transparency", F), s("visual.uieffects", F)]), "Benutzerdefiniert (1 von 2 Effekten aus)", "Effekte gezählt (ohne Transparenz/Hauptschalter)");
eq(visualSummary([s("visual.dropshadow", F), s("visual.minmax", F)]), "reduziert (alle aus)", "reduziert");

// --- Bericht -------------------------------------------------------------------------------------------
const st: PerfState = {
  settings: [
    s("power.scheme", { k: "guid", v: "381b4222-f694-41f0-9685-ff5bb260df2e" }, { kind: "scheme", label: "Energiesparplan", options: [{ value: { k: "guid", v: "381b4222-f694-41f0-9685-ff5bb260df2e" }, label: "Ausgewogen" }] }),
    s("power.display.ac", { k: "num", v: 600 }, { kind: "minutes", label: "Bildschirm ausschalten nach (Netz)" }),
    s("power.faststart", T, { label: "Schnellstart", avail: "policy" }),
    s("visual.dropshadow", F),
    s("visual.minmax", T),
    s("visual.transparency", T, { value: UNSET, label: "Transparenzeffekte" }),
    s("visual.fontsmoothing", T, { kind: "info", label: "Bildschirmschriftarten glätten", avail: "readonly" }),
    sugg("1", T, { value: UNSET }),
    sugg("2", T, { value: UNSET }),
  ],
  startup: [e("Spotify <Beta>", true), e("Teams", false)],
  startupNotes: [],
  caps: { powerMode: false, battery: true, admin: false, win11: false, build: 19045, balancedActive: true, hibernate: true },
  modes: [],
  currentMode: null,
  history: { entries: [{ id: "x", at, label: "Modus Leistung angewendet", items: 40 }], hiddenForeign: 0, notice: null },
  drift: [],
};
const sec = perfSection(st);
const val = (label: string) => sec.rows.find((r) => r.label === label)?.value;
eq(sec.id, "perf", "Abschnitt-ID");
eq(sec.title, "Leistung & Einstellungen", "Abschnitt-Titel");
eq(val("Modus"), "Benutzerdefiniert", "Modus Benutzerdefiniert");
eq(val("Energiesparplan"), "Ausgewogen", "Plan mit Namen");
eq(val("Bildschirm ausschalten nach (Netz)"), "10 Min", "Zeitlimit");
has(val("Schnellstart") ?? "", "Richtlinie", "Richtlinie im Bericht");
eq(val("Visuelle Effekte"), "Benutzerdefiniert (1 von 2 Effekten aus)", "Effekte zusammengefasst");
has(val("Transparenzeffekte") ?? "", "nicht gesetzt", "nicht gesetzt erklärt");
has(val("Vorgeschlagene Inhalte") ?? "", "Windows-Standard", "Extras-Zeile");
eq(val("Autostart"), "1 eingeschaltet · 1 ausgeschaltet", "Autostart gezählt");
eq(val("Letzte Änderung durch Sys-Conf"), "07.12.2026, 08:41 – Modus Leistung angewendet", "letzte Änderung de-CH");
eq(sec.tables[0].rows.length, 1, "nur eingeschaltete Autostarts in der Liste");
eq(sec.tables[0].columns, ["Name", "Hersteller", "Quelle", "Programm"], "Spalten");
const meta: ReportMeta = { computerName: "PC-1", model: "Test", serial: "X", createdAt: new Date(2026, 11, 7, 9, 0), version: "0.5.0", admin: false };
const html = renderHtml(meta, [sec]);
const txt = renderText(meta, [sec]);
eq(html.includes("<Beta>") || html.includes("<AG>"), false, "HTML escaped");
has(html, "Spotify &lt;Beta&gt;", "Sonderzeichen als Entitäten");
eq(html.includes("geheim") || txt.includes("geheim") || txt.includes("--token"), false, "nie Argumente aus der Befehlszeile im Bericht");
has(txt, "C:\\Programme\\Spotify <Beta>.exe", "Programmpfad im Text-Bericht");
eq(perfSection(null).notes?.length, 1, "nicht lesbar → Hinweis statt Absturz");
has(perfSection(st).notes?.[0] ?? "", "ändert nichts", "Bericht ändert nichts");

// --- TS = Mock = Rust -------------------------------------------------------------------------------
const powerRs = read("../src-tauri/src/perf/power.rs");
const visualRs = read("../src-tauri/src/perf/visual.rs");
const snapRs = read("../src-tauri/src/perf/snapshot.rs");
const modesRs = read("../src-tauri/src/perf/modes.rs");
const mock = read("../src/mock-perf.ts");
const rsTimeouts = JSON.parse(/pub const TIMEOUTS: \[u32; 12\] = (\[[^\]]+\]);/.exec(powerRs)![1]);
eq(JSON.parse(/const TIMEOUTS = (\[[^\]]+\]);/.exec(mock)![1]), rsTimeouts, "Zeitlimits: Mock = Rust");
const table = (name: string) => [...new RegExp(`pub const ${name}: &\\[\\(&str, bool\\)\\] = &\\[([\\s\\S]*?)\\];`).exec(visualRs)![1].matchAll(/\("([\w.]+)", (true|false)\)/g)].map((m) => m[1]);
const mockReduced = JSON.parse(/const REDUCED = (\[[^\]]+\]);/.exec(mock)![1].replace(/'/g, '"'));
eq(mockReduced, table("REDUCED"), "Tabelle „Reduziert“: Mock = Rust");
eq(["visual.uieffects", ...mockReduced, "visual.dragfull"], table("STANDARD"), "Tabelle „Windows-Standard“: Mock = Rust");
eq(Number(/pub const MAX_PER_OWNER: usize = (\d+);/.exec(snapRs)![1]), MAX_HISTORY, "höchstens 10 Snapshots wie snapshot.rs");
for (const [id, label] of Object.entries(MODE_LABEL)) {
  const variant = id[0].toUpperCase() + id.slice(1);
  has(modesRs, `ModeId::${variant} => "${label}"`, `Modus ${label} heisst in Rust gleich`);
}
for (const g of ["961cc777-2547-4f9d-8174-7d86181b8a7a", "00000000-0000-0000-0000-000000000000", "ded574b5-45a0-4f42-8737-46345c09c238"]) {
  has(powerRs, g, `Energiemodus-GUID ${g.slice(0, 8)} in power.rs`);
  has(mock, g, `Energiemodus-GUID ${g.slice(0, 8)} im Mock`);
}

// --- Schweizer Rechtschreibung --------------------------------------------------------------------
const files = [
  "../src/perfutil.ts",
  "../src/perfstore.ts",
  "../src/perftypes.ts",
  "../src/mock-perf.ts",
  "../src/views/power.ts",
  ...readdirSync(new URL("../src/views/power/", import.meta.url)).map((f) => `../src/views/power/${f}`),
  ...readdirSync(new URL("../src-tauri/src/perf/", import.meta.url)).map((f) => `../src-tauri/src/perf/${f}`),
];
for (const f of files) eq(read(f).includes("ß"), false, `ss statt ß: ${f.replace("../", "")}`);
