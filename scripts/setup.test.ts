// Tests des Moduls „Einrichten“ (src/setuputil.ts): npm test
// Planer, Ablauf, Whitelist, Negativliste, winget-Argumente, Exit-Codes, Preset-Parser und Protokoll
// testet cargo test in src-tauri/src/setup/. Hier: Vormerken, Preset übernehmen, Sperren der Gruppen,
// Ergebnis-Texte, Updates-Anzeige (de-CH), Bericht „Einrichtung“ (Escaping) und dass TS, Mock und Rust
// dieselben IDs verwenden.
import { readdirSync, readFileSync } from "node:fs";
import {
  emptyPending,
  gate,
  GROUP_HEAD,
  logLine,
  mergePreset,
  mergeRows,
  pendingSummary,
  pendingTotal,
  presetSelection,
  prune,
  recommendApps,
  resultSummary,
  searchElapsed,
  setupRequest,
  setupSection,
  sortUpdates,
  toggleApp,
  toggleProgram,
  updatesSummary,
  updateSize,
  validProgramId,
  foreignLogText,
} from "../src/setuputil.ts";
import type { SettingState } from "../src/perftypes.ts";
import type { AppRow, Preset, SetupRow, SetupState, UpdateItem } from "../src/setuptypes.ts";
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

function st(id: string, eff: boolean | null, over: Partial<SettingState> = {}): SettingState {
  return {
    id,
    group: id.startsWith("privacy") ? "privacy" : "shell",
    label: id,
    help: "",
    kind: "toggle",
    value: eff === null ? { k: "unset" } : { k: "bool", v: eff },
    effective: eff === null ? null : { k: "bool", v: eff },
    avail: "ok",
    why: "",
    admin: false,
    relogin: false,
    win11Only: false,
    unsettable: true,
    options: [],
    uiGroup: null,
    ...over,
  };
}
const SETTINGS = [st("privacy.advertising_id", true), st("explorer.file_ext", false), st("taskbar.align_left", null, { avail: "missing", win11Only: true })];
const row = (id: string, over: Partial<AppRow> = {}): AppRow => ({ id, label: id, publisher: "Microsoft", summary: "", win: "both", category: "services", recommended: false, note: null, version: "1", locked: null, ...over });
const APPS = [row("solitaire", { recommended: true }), row("xbox"), row("bing_news", { recommended: true, locked: "Richtlinie" })];

// --- Vormerken ------------------------------------------------------------------------------------
{
  let p = emptyPending();
  eq(pendingTotal(p, SETTINGS), 0, "leer = 0 vorgemerkt");
  p = toggleApp(p, "xbox", true);
  p = toggleProgram(p, "7zip.7zip", true);
  p = toggleProgram(p, "7ZIP.7zip", true);
  eq(p.programs.size, 1, "winget-IDs ohne Gross/Klein doppelt");
  eq(pendingTotal(p, SETTINGS), 2, "Apps + Programme zählen");
  eq(pendingSummary(1), "1 Änderung vorgemerkt", "Einzahl");
  eq(pendingSummary(1234), "1'234 Änderungen vorgemerkt", "Mehrzahl, de-CH");
  p = recommendApps(p, APPS);
  eq([...p.apps].sort(), ["solitaire", "xbox"], "Empfehlungen nur wählbare (gesperrte nicht)");
  p = toggleApp(p, "xbox", false);
  const req = setupRequest(p, true);
  eq(req.apps, ["solitaire"], "Anfrage: nur IDs");
  eq(req.programs, [{ id: "7ZIP.7zip", fromPreset: false }], "Anfrage: Programm mit Herkunft");
  eq(req.allUsers, true, "Anfrage: Konto-Wahl");
  eq(presetSelection(p).programs, ["7ZIP.7zip"], "Preset speichern: nur IDs");
  // Ist-Zustand erreicht oder App weg → fällt raus
  const pruned = prune({ ...p, apps: new Set(["solitaire", "gibts_nicht"]) }, SETTINGS, APPS);
  eq([...pruned.apps], ["solitaire"], "nicht (mehr) installierte Apps fallen raus");
}

// --- Preset übernehmen (führt nie etwas aus) -----------------------------------------------------
{
  const preset: Preset = {
    name: "Test",
    description: "",
    settings: [
      { id: "privacy.advertising_id", value: { k: "bool", v: false } },
      { id: "explorer.file_ext", value: { k: "bool", v: false } },
      { id: "taskbar.align_left", value: { k: "bool", v: true } },
    ],
    apps: ["solitaire", "bing_news", "copilot"],
    programs: [
      { id: "7zip.7zip", curated: true },
      { id: "MusterAG.Tool", curated: false },
    ],
    skipped: [{ what: "Feld", value: "befehl", reason: "unbekannt" }],
  };
  const r = mergePreset(emptyPending(), preset, SETTINGS, APPS);
  eq([...r.pending.settings.keys()], ["privacy.advertising_id"], "schon so → nicht vorgemerkt; gibt es nicht → übersprungen");
  eq([...r.pending.apps], ["solitaire"], "gesperrt und nicht installiert → nicht vorgemerkt");
  eq([...r.pending.programs], [["7zip.7zip", false], ["MusterAG.Tool", true]], "eigene IDs als „aus dem Preset“ markiert");
  eq(r.added, 4, "Anzahl neu vorgemerkt");
  eq(r.notes.some((n) => n.includes("gibt es auf diesem System nicht")), true, "Hinweis: Einstellung fehlt");
  eq(r.notes.some((n) => n.includes("nicht installiert")), true, "Hinweis: App fehlt");
  eq(r.notes.some((n) => n.includes("unbekannt")), true, "Hinweis: Unbekanntes übersprungen");
}

// --- Sheet: Gruppen und Häkchen ------------------------------------------------------------------
{
  const plan = { settingsCount: 2, appsCount: 1, programsCount: 1 };
  eq(gate(plan, { apps: false, programs: false, licenses: false }), { settings: true, apps: false, programs: false, any: true }, "ohne Häkchen nur Einstellungen");
  eq(gate(plan, { apps: true, programs: true, licenses: false }).programs, false, "Programme ohne Lizenzhäkchen gesperrt");
  eq(gate(plan, { apps: true, programs: true, licenses: true }), { settings: true, apps: true, programs: true, any: true }, "alles bestätigt");
  eq(gate({ settingsCount: 0, appsCount: 1, programsCount: 0 }, { apps: false, programs: false, licenses: false }).any, false, "nur Apps ohne Häkchen → [Anwenden] gesperrt");
  has(GROUP_HEAD.appEntfernen.text, "Nicht rückgängig über Sys-Conf", "Kopfsatz Apps");
  has(GROUP_HEAD.programmInstallieren.text, "Braucht Internet", "Kopfsatz Programme");
  has(GROUP_HEAD.einstellung.text, "Rückgängig", "Kopfsatz Einstellungen");
}

// --- Ergebnis ------------------------------------------------------------------------------------
{
  const r = (result: SetupRow["result"], uiGroup: string | null = null): SetupRow => ({ kind: "appEntfernen", id: "x", label: "x", result, reason: "", fromText: "", toText: "", output: "", needsAdmin: false, uiGroup });
  eq(resultSummary({ rows: [r("done"), r("rebootNeeded"), r("failed"), r("skipped")], cancelled: true }), "2 erledigt · 1 übersprungen · 1 fehlgeschlagen · angehalten", "Zusammenfassung");
  eq(resultSummary({ rows: [], cancelled: false }), "Nichts zu tun", "leer");
  eq(mergeRows([r("done", "g"), r("done", "g"), r("failed", "g")]).length, 2, "Zeilengruppe einmal pro Ergebnis");
  eq(logLine({ kind: "programmInstallieren", label: "7-Zip", result: "alreadyDone" }), "Programm installieren: 7-Zip – schon erledigt", "Protokollzeile");
  has(foreignLogText(2), "anderen PC", "fremde Einträge nur gezählt");
  eq(foreignLogText(0), "", "keine fremden Einträge");
}

// --- Updates -------------------------------------------------------------------------------------
{
  const u = (category: UpdateItem["category"], title: string, size: number | null = null, reboot = false): UpdateItem => ({ title, kb: null, category, size, reboot });
  const list = [u("driver", "B-Treiber"), u("other", "Defender"), u("security", "Kumulativ", 912_000_000, true), u("quality", ".NET")];
  eq(sortUpdates(list).map((x) => x.category), ["security", "quality", "driver", "other"], "Sortierung: Sicherheit zuerst");
  eq(updatesSummary(list), "4 Updates ausstehend: 1 Sicherheit, 1 Qualität, 1 Treiber, 1 Sonstige · teils mit Neustart", "Zusammenfassung");
  eq(updatesSummary([]), "Keine ausstehenden Updates gefunden.", "keine Updates");
  eq(updateSize(912_000_000), "ca. 870 MB", "Grösse de-CH (1024er)");
  eq(updateSize(1_500_000_000), "ca. 1.4 GB", "Grösse mit Dezimalpunkt");
  eq(updateSize(null), "–", "unbekannt");
  eq(updateSize(-1), "–", "negativ");
  eq(searchElapsed(12), "Suche läuft … 12 s", "Zeit statt Prozent");
  eq(searchElapsed(65), "Suche läuft … 1 Min 05 s", "über eine Minute");
}

// --- ID-Regel: gleich wie winget::valid_custom_id (gleiche Fälle wie der Rust-Test) ---------------
{
  for (const ok of ["7zip.7zip", "Notepad++.Notepad++", "Adobe.Acrobat.Reader.64-bit", "Vendor.App_Name", "A.b"]) eq(validProgramId(ok), true, `ID gültig: ${ok}`);
  for (const bad of ["", "7zip", "-7zip.7zip", ".start", "ende.", "a..b", "a b.c", '"a.b"', "C:\\Tools\\x.exe", "https://x.example/a.b", "a.b;calc", "a.b%PATH%"]) eq(validProgramId(bad), false, `ID ungültig: ${JSON.stringify(bad)}`);
  eq(validProgramId(`a.${"b".repeat(126)}`), true, "128 Zeichen erlaubt");
  eq(validProgramId(`a.${"b".repeat(127)}`), false, "129 Zeichen zu lang");
  const rs = read("../src-tauri/src/setup/winget.rs");
  has(rs, "^[A-Za-z0-9][A-Za-z0-9._+-]{0,127}$", "Rust dokumentiert dieselbe Regel");
}

// --- Bericht „Einrichtung“ -----------------------------------------------------------------------
{
  const state: SetupState = {
    apps: { available: true, reason: "", rows: [row("solitaire", { label: "Solitaire <b>&</b>" })] },
    winget: { available: true, version: "1.26.430.0", reason: "" },
    programs: [],
    admin: false,
    win11: true,
    build: 26100,
    keyboard: { language: "Deutsch (Schweiz)", layout: "Swiss German", id: "00000807" },
    log: { entries: [{ at: 1_796_630_460, kind: "appEntfernen", label: "Microsoft News", id: "bing_news", result: "done", reason: "C:\\geheim" }], hiddenForeign: 1, notice: null },
    presets: [],
    rebootPending: false,
  };
  const sec = setupSection(state, SETTINGS, null);
  eq(sec.title, "Einrichtung", "Abschnittstitel");
  eq(sec.rows[0], { label: "winget", value: "verfügbar (App Installer 1.26.430.0)" }, "winget mit Version");
  has(sec.rows[1].value, "Solitaire", "Apps der Liste");
  const setTable = sec.tables[0];
  eq(setTable.rows.length, 3, "nur Einstellungen dieses Moduls");
  eq(setTable.rows.find((r) => r[0] === "taskbar.align_left")?.[1], "gibt es hier nicht", "fehlende Einstellung");
  const logTable = sec.tables[1];
  eq(logTable.rows[0].slice(1), ["App entfernen: Microsoft News", "erledigt"], "Protokoll: Schritt und Ergebnis");
  eq(/^\d\d\.\d\d\.\d{4}, \d\d:\d\d$/.test(logTable.rows[0][0]), true, "Zeitpunkt ohne Sekunden (de-CH)");
  eq(JSON.stringify(sec).includes("geheim"), false, "keine Gründe/Pfade aus dem Protokoll im Bericht");
  const meta: ReportMeta = { computerName: "PC", model: "M", serial: "S", createdAt: new Date(2026, 11, 7, 10, 0), version: "0.6.0", admin: false };
  const html = renderHtml(meta, [sec]);
  has(html, "Solitaire &lt;b&gt;&amp;&lt;/b&gt;", "HTML escaped");
  eq(html.includes("<b>&</b>"), false, "kein rohes HTML");
  has(renderText(meta, [sec]), "Einrichtung", "Textbericht");
  eq(setupSection(null, null, null).notes?.[0]?.includes("nicht gelesen"), true, "ohne Zustand: Hinweis statt Absturz");
  const none = setupSection({ ...state, apps: { available: false, reason: "x", rows: [] }, winget: { available: false, version: null, reason: "x" } }, null, null);
  eq(none.rows[0].value, "nicht verfügbar", "winget fehlt");
  eq(none.rows[1].value, "nicht verfügbar", "Paketverwaltung fehlt");
}

// --- Gleiche IDs in TS-Mock und Rust --------------------------------------------------------------
{
  const ids = (text: string, re: RegExp) => [...text.matchAll(re)].map((m) => m[1]);
  const appxRs = read("../src-tauri/src/setup/appx.rs");
  const appsBlock = appxRs.slice(appxRs.indexOf("pub const APPS"), appxRs.indexOf("pub fn app("));
  const rustApps = ids(appsBlock, /App \{ id: "([a-z0-9_]+)"/g);
  const mock = read("../src/mock-setup.ts");
  const mockApps = ids(mock.slice(mock.indexOf("MOCK_APPS"), mock.indexOf("MOCK_PROGRAMS")), /\{ id: "([a-z0-9_]+)", label/g);
  eq(mockApps, rustApps, "Apps-Liste: Mock = Rust");
  const wingetRs = read("../src-tauri/src/setup/winget.rs");
  const rustProgs = ids(wingetRs.slice(wingetRs.indexOf("pub const CURATED"), wingetRs.indexOf("pub fn curated")), /Program \{ id: "([^"]+)"/g);
  const mockProgs = ids(mock.slice(mock.indexOf("MOCK_PROGRAMS"), mock.indexOf("const installed")), /\{ id: "([^"]+)", name/g);
  eq(mockProgs, rustProgs, "Programme: Mock = Rust");
  eq(rustProgs.length, 20, "20 kuratierte Programme (Etappe 7: Browser-Gruppe, Chrome und Firefox dorthin verschoben)");
  const settingsRs = read("../src-tauri/src/setup/settings.rs");
  const rustSettings = ids(settingsRs.slice(settingsRs.indexOf("pub const DEFS"), settingsRs.indexOf("pub const NOTE_EXPLORER")), /"((?:privacy|explorer|taskbar|start)\.[a-z_]+)"/g);
  const mockPerf = read("../src/mock-perf.ts");
  const mockSettings = ids(mockPerf, /id: "((?:privacy|explorer|taskbar|start)\.[a-z_]+)"/g);
  eq(mockSettings, rustSettings, "Einstellungen: Mock = Rust");
  const builtinRs = read("../src-tauri/src/setup/presets.rs");
  for (const id of ["solitaire", "bing_news", "bing_weather", "tips", "clipchamp", "teams_personal", "feedback_hub", "power_automate"]) {
    has(builtinRs.slice(builtinRs.indexOf("BUILTIN_JSON"), builtinRs.indexOf("pub fn builtin")), `"${id}"`, `Beispiel-Preset enthält ${id}`);
  }
  for (const no of ["\"xbox\"", "\"copilot\"", "\"phone_link\"", "\"todo\""]) eq(builtinRs.slice(builtinRs.indexOf("BUILTIN_JSON"), builtinRs.indexOf("pub fn builtin")).includes(no), false, `Beispiel-Preset ohne ${no}`);
  // Quellen-Datei nennt jede ID
  const quellen = read("../docs/einrichten-quellen.md");
  for (const id of [...rustApps, ...rustProgs, ...rustSettings]) has(quellen, `\`${id}\``, `Quelle dokumentiert: ${id}`);
}

// --- Schweizer Rechtschreibung --------------------------------------------------------------------
const files = [
  "../src/setuputil.ts",
  "../src/setupstore.ts",
  "../src/setuptypes.ts",
  "../src/mock-setup.ts",
  "../src/views/setup.ts",
  "../docs/einrichten-quellen.md",
  ...readdirSync(new URL("../src/views/setup/", import.meta.url)).map((f) => `../src/views/setup/${f}`),
  ...readdirSync(new URL("../src-tauri/src/setup/", import.meta.url)).map((f) => `../src-tauri/src/setup/${f}`),
];
for (const f of files) eq(read(f).includes("ß"), false, `ss statt ß: ${f.replace("../", "")}`);
