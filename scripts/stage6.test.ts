// Tests der Etappe 6 (Design und Layout): Statusmeldungen beim Modulwechsel, Zeitlimit der
// Laufwerks-Gesundheit … – npm test
import { acceptMsg, APP_OWNER, keepOnSwitch } from "../src/statusmsg.ts";
import { HEALTH_TIMEOUT_MS, TIMEOUT_TEXT, withTimeout } from "../src/infoutil.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) { console.log("FAIL", msg, A, "!=", B); process.exitCode = 1; }
  else console.log("ok  ", msg);
};

// ---- Statusleiste: Meldungen gehören zu ihrem Modul ---------------------------------------
{
  const m = acceptMsg("Modus „Ausgewogen“ vorgemerkt", "info", undefined, "power");
  eq(m?.owner, "power", "ohne Angabe gehört die Meldung dem offenen Modul");
  eq(keepOnSwitch(m, "infos"), false, "Wechsel Leistung → Infos: Meldung verschwindet");
  eq(keepOnSwitch(m, "setup"), false, "Wechsel Leistung → Einrichten: Meldung verschwindet");
  eq(keepOnSwitch(m, "power"), true, "gleiches Modul: Meldung bleibt");
  eq(acceptMsg("Prüfung fertig", "ok", "checks", "infos"), null, "verspätete Meldung eines anderen Moduls wird verworfen");
  eq(acceptMsg("Prüfung fertig", "ok", "checks", "checks")?.owner, "checks", "eigenes Modul offen: Meldung erscheint");
  const app = acceptMsg("config.json war defekt", "error", APP_OWNER, "overview");
  eq(app?.owner, APP_OWNER, "App-Meldung angenommen");
  eq(keepOnSwitch(app, "infos"), true, "App-Meldung bleibt beim Modulwechsel");
  eq(keepOnSwitch(null, "infos"), false, "keine Meldung → nichts zu behalten");
  eq(keepOnSwitch(acceptMsg("x", "info", undefined, null), "infos"), false, "Meldung ohne Modul verschwindet beim Wechsel");
}

// ---- Laufwerks-Gesundheit: „wird geprüft …“ endet immer ---------------------------------
{
  eq(HEALTH_TIMEOUT_MS > 20_000, true, "Frontend-Zeitlimit liegt über dem PowerShell-Limit (20 s)");
  const never = new Promise<string>(() => {});
  const t0 = Date.now();
  const r = await withTimeout(never, 30).then(() => "ok", (e) => String(e));
  eq(r, TIMEOUT_TEXT, "hängende Abfrage endet mit Zeitüberschreitung");
  eq(Date.now() - t0 < 1000, true, "… und zwar nach dem Zeitlimit");
  eq(await withTimeout(Promise.resolve(7), 1000), 7, "schnelle Antwort kommt durch");
  eq(await withTimeout(Promise.reject("kaputt"), 1000).catch((e) => e), "kaputt", "Fehler kommt unverändert durch");
}

// ---- Übersicht: Anordnung der Karten -----------------------------------------------------
import { checkLines, CHECK_LINES_MAX, checksWhen, dashAreas, dashColumns, DASH_FOUR_COLS_MIN, perfIsFlat, smartStatus, tempBar, tempWord, windowsBuild, windowsShort, writtenText } from "../src/overviewutil.ts";
import type { Finding } from "../src/checktypes.ts";
{
  eq(dashColumns(868), 3, "1100 × 680 (868 px Inhalt): drei Spalten");
  eq(dashColumns(1134), 4, "1366 × 728 (1134 px Inhalt): vier Spalten");
  eq(dashColumns(1414), 4, "1646 × 981: vier Spalten");
  eq(dashColumns(DASH_FOUR_COLS_MIN - 1), 3, "knapp unter der Grenze: drei");
  eq(dashColumns(DASH_FOUR_COLS_MIN), 4, "genau an der Grenze: vier");
  eq(dashColumns(1134, 14), 3, "grössere Schrift (14 px): Grenze wächst mit → drei Spalten");

  const cells = (areas: string[]) => areas.map((r) => r.split(" "));
  const all = ["system", "temps", "net", "storage", "battery", "checks", "perf"];
  for (const cols of [3, 4] as const) {
    for (const bat of [true, false]) {
      const a = cells(dashAreas(cols, bat));
      const name = `${cols} Spalten ${bat ? "mit" : "ohne"} Akku`;
      eq(a.every((r) => r.length === cols), true, `${name}: jede Zeile voll (kein Loch)`);
      const used = new Set(a.flat());
      eq(all.filter((c) => (c === "battery" ? bat : true)).every((c) => used.has(c)), true, `${name}: alle Karten da`);
      eq(used.has("battery"), bat, `${name}: Akku-Karte ${bat ? "da" : "fehlt"}`);
      // jede Karte bildet ein zusammenhängendes Rechteck in einer Zeile
      for (const c of used) {
        const rows = a.map((r, i) => (r.includes(c) ? i : -1)).filter((i) => i >= 0);
        eq(rows.length, 1, `${name}: ${c} in genau einer Zeile`);
        const r = a[rows[0]];
        const first = r.indexOf(c), last = r.lastIndexOf(c);
        eq(r.slice(first, last + 1).every((x) => x === c), true, `${name}: ${c} zusammenhängend`);
      }
    }
  }
  eq(dashAreas(4, true), ["system temps net storage", "battery checks checks perf"], "4 Spalten mit Akku wie vorgegeben");
  eq(dashAreas(4, false)[1], "perf checks checks checks", "4 Spalten ohne Akku: Leistung, Checks über 3 Spalten");
  eq(dashAreas(3, true), ["system temps net", "storage battery checks", "perf perf perf"], "3 Spalten mit Akku wie vorgegeben");
  eq(dashAreas(3, false)[1], "storage checks checks", "3 Spalten ohne Akku: Checks über 2 Spalten");
  eq(perfIsFlat(3), true, "3 Spalten: Leistung flach");
  eq(perfIsFlat(4), false, "4 Spalten: Leistung als Karte");
}

// ---- Übersicht: Zeilen der Karte „Letzte Checks“ -------------------------------------------
{
  const f = (id: string, status: Finding["status"], title = id, value = ""): Finding => ({ id, group: "windows", title, status, value, explain: "", steps: [], open: null, admin: false, details: [] });
  const goods = (n: number) => Array.from({ length: n }, (_, i) => f(`g${i}`, "good"));
  const mixed = [f("h1", "hint", "Neustart ausstehend", "Update"), f("p1", "problem", "Virenschutz", "aus"), f("h2", "hint", "Defender-Signaturen", "6 Tage alt"), ...goods(14)];
  const l = checkLines(mixed, true);
  eq(l.map((x) => x.kind), ["err", "warn", "warn", "ok"], "Reihenfolge: Probleme vor Hinweisen, dann bestanden");
  eq(l[0].text, "Virenschutz (aus)", "Klartext mit kurzem Wert");
  eq(l[3].text, "14 weitere bestanden", "„N weitere bestanden“");
  const many = [...Array.from({ length: 6 }, (_, i) => f(`h${i}`, "hint")), ...goods(3), f("u", "unknown")];
  const lm = checkLines(many, true);
  eq(lm.length, CHECK_LINES_MAX + 1, "höchstens drei Punkt-Zeilen + eine Zeile bestanden");
  eq(lm[2].text, "4 weitere Hinweise", "was nicht passt, wird zusammengefasst");
  eq(lm[3].text, "3 weitere bestanden · 1 nicht prüfbar", "nicht prüfbar nur erwähnt, wenn es welche gibt");
  eq(checkLines(goods(5), true).map((x) => x.text), ["5 bestanden"], "alles gut: nur „bestanden“");
  const mix = [f("p1", "problem"), f("p2", "problem"), f("p3", "problem"), f("h1", "hint")];
  eq(checkLines(mix, true)[2], { kind: "err", text: "2 weitere Punkte", title: "p3, h1" }, "gemischt versteckt: „weitere Punkte“, rot");
  eq(checkLines([...mix.slice(0, 3), f("p4", "problem")], true)[2].text, "2 weitere Probleme", "nur Probleme versteckt");
  eq(checkLines([f("u", "unknown")], true).map((x) => x.kind), ["off"], "nur nicht prüfbar: graue Zeile");
  eq(checkLines([f("x", "hint", "Neustart ausstehend", "ja (Windows Update)")], true)[0].text, "Neustart ausstehend", "Wert mit Klammer/ja bleibt im Tooltip");
  const w11 = [f("win11-verdict", "problem"), ...goods(2)].map((x, i) => (i === 0 ? { ...x, group: "win11" as const } : x));
  eq(checkLines(w11, true).map((x) => x.kind), ["ok"], "Windows 11: Bereitschaft zählt nicht");
  eq(checkLines(w11, false)[0].kind, "err", "Windows 10: Gesamturteil zählt");
  const now = new Date(2026, 11, 8, 15, 0);
  eq(checksWhen(new Date(2026, 11, 8, 14, 2).getTime() / 1000, now), "heute, 14:02", "Zeitpunkt heute");
  eq(checksWhen(new Date(2026, 11, 7, 8, 54).getTime() / 1000, now), "gestern, 08:54", "Zeitpunkt gestern");
  eq(checksWhen(new Date(2026, 11, 1, 8, 54).getTime() / 1000, now), "01.12.2026, 08:54", "älter: Datum");
}

// ---- Übersicht: Temperaturbalken, SMART, Kopf -------------------------------------------------
{
  eq(tempBar({ value: 52, level: "ok" }), { fraction: 0.52 }, "52 °C → 52 % breit, normal (blau)");
  eq(tempBar({ value: 0, level: "ok" })?.fraction, 0, "0 °C → leer");
  eq(tempBar({ value: 100, level: "hot" }), { fraction: 1, kind: "err" }, "100 °C → voll, rot");
  eq(tempBar({ value: 120, level: "hot" })?.fraction, 1, "über 100 °C → höchstens 100 %");
  eq(tempBar({ value: -5, level: "ok" })?.fraction, 0, "unter 0 °C → 0");
  eq(tempBar({ value: 83, level: "warm" })?.kind, "warn", "warm → orange");
  eq(tempBar(null), null, "fehlender Wert → kein Balken");
  eq(tempBar({ value: Number.NaN, level: "ok" }), null, "ungültiger Wert → kein Balken");
  eq([tempWord("ok"), tempWord("warm"), tempWord("hot")], [null, "warm", "heiss"], "Wort nur bei warm/heiss, „ss“");
  const det = (marks: { level: "warn" | "err"; text: string }[], written: number | null = null) => ({ s: "ok" as const, v: { protocol: "nvme" as const, ata: null, marks, nvme: written === null ? null : ({ dataWrittenBytes: written } as never) } });
  eq(smartStatus(det([])).text, "Gut", "SMART ohne Markierung: Gut");
  eq(smartStatus(det([{ level: "warn", text: "x" }])).kind, "warn", "SMART-Warnung");
  eq(smartStatus(det([{ level: "warn", text: "x" }, { level: "err", text: "y" }])).kind, "err", "Fehler vor Warnung");
  eq(smartStatus({ s: "admin" }).text, "Adminrechte nötig", "SATA ohne Adminrechte");
  eq(smartStatus({ s: "na", why: "USB" }), { kind: "off", text: "nicht verfügbar", title: "USB" }, "nicht verfügbar mit Grund");
  eq(writtenText(det([], 18_400_000_000_000)), "18.4 TB", "Geschrieben in TB");
  eq(writtenText(det([])), null, "ohne Wert entfällt die Zeile");
  eq(writtenText({ s: "na", why: "x" }), null, "nicht verfügbar → keine Zeile");
  const w = { build: 26100, ubr: 2605, name: "Windows 11 Pro", displayVersion: "24H2" } as never;
  eq(windowsShort(w), "Windows 11 Pro 24H2", "Kopf: Ausgabe und Version");
  eq(windowsBuild(w), "Build 26100.2605", "Build im Tooltip");
}

// ---- Einrichten: kompakte Zeilen --------------------------------------------------------
import { publisherShown, winOnlyLabel } from "../src/setuputil.ts";
{
  eq(publisherShown("Microsoft"), null, "Microsoft wird nicht in jeder Zeile wiederholt");
  eq(publisherShown("Microsoft Corporation"), null, "Microsoft Corporation ebenso");
  eq(publisherShown("Igor Pavlov"), "Igor Pavlov", "andere Hersteller bleiben");
  eq(publisherShown(""), null, "leer → nichts");
  eq(winOnlyLabel("both"), null, "„Windows 10 und 11“ → kein Abzeichen");
  eq(winOnlyLabel("w11"), "nur Windows 11", "Einschränkung → Abzeichen");
  eq(winOnlyLabel("w10"), "nur Windows 10", "nur Windows 10");
}

// ---- Programme und „Von Hand installieren“ ----------------------------------------------------
import { readFileSync } from "node:fs";
import { HAND_INSTALL, validProgramId } from "../src/setuputil.ts";
{
  const read = (p: string) => readFileSync(new URL(p, import.meta.url), "utf-8");
  const wingetRs = read("../src-tauri/src/setup/winget.rs");
  const curated = wingetRs.slice(wingetRs.indexOf("pub const CURATED"), wingetRs.indexOf("pub fn curated"));
  for (const id of ["AntibodySoftware.WizTree", "voidtools.Everything", "Apple.iTunes"]) {
    eq(curated.includes(`id: "${id}"`), true, `neue Programm-ID in der kuratierten Liste: ${id}`);
    eq(validProgramId(id), true, `ID-Regel gilt: ${id}`);
  }
  eq(/id: "AntibodySoftware\.WizTree"[^\n]*note: Some\(WIZTREE_NOTE\)/.test(curated), true, "WizTree trägt den Lizenz-Hinweis (Zeile und Sheet)");
  eq(wingetRs.includes("pro Standort"), true, "WizTree-Hinweis: Lizenz pro Standort");
  const presetsRs = read("../src-tauri/src/setup/presets.rs");
  const builtin = presetsRs.slice(presetsRs.indexOf("BUILTIN_JSON"), presetsRs.indexOf("pub fn builtin"));
  for (const id of ["WizTree", "Everything", "iTunes"]) eq(builtin.includes(id), false, `nicht im mitgelieferten Preset: ${id}`);

  // Link-Liste: IDs im Frontend = Backend, Adressen nur im Backend (und im Mock zur Anzeige)
  const linksRs = read("../src-tauri/src/links.rs");
  const rustLinks = [...linksRs.slice(linksRs.indexOf("pub const LINKS"), linksRs.indexOf("pub fn url_for")).matchAll(/Link \{ id: "([^"]+)", url: "([^"]+)" \}/g)].map((m) => [m[1], m[2]]);
  eq(rustLinks.length >= 4, true, "Link-Liste im Backend gefunden");
  const used = HAND_INSTALL.flatMap((x) => x.links.map((l) => l.id));
  for (const id of used) eq(rustLinks.some(([r]) => r === id), true, `Knopf-ID steht in links.rs: ${id}`);
  const mock = read("../src/mock-setup.ts");
  const mockLinks = [...mock.slice(mock.indexOf("MOCK_LINKS")).matchAll(/\{ id: "([^"]+)", url: "([^"]+)" \}/g)].map((m) => [m[1], m[2]]);
  eq(mockLinks, rustLinks, "Mock-Links = Backend (IDs und Adressen)");
  const setupUtil = read("../src/setuputil.ts");
  const handBlock = setupUtil.slice(setupUtil.indexOf("export const HAND_INSTALL"));
  eq(/https?:\/\/|ms-windows-store:/.test(handBlock.slice(0, handBlock.indexOf("];"))), false, "keine Adresse im Frontend (nur IDs)");
  eq(rustLinks.every(([, u]) => u.startsWith("https://") || u.startsWith("ms-windows-store://pdp/?ProductId=")), true, "nur https und Store-Seite");
  eq(rustLinks.find(([id]) => id === "pcmanager-store")?.[1], "ms-windows-store://pdp/?ProductId=9PM860492SZD", "PC Manager: Store-URI laut Learn");

  // „Von Hand“ nie vormerkbar/nie im Preset: Schlüssel und Link-IDs sind keine gültigen winget-IDs
  for (const x of HAND_INSTALL) {
    eq(validProgramId(x.key), false, `Von Hand nie als Programm vormerkbar: ${x.key}`);
    for (const l of x.links) eq(validProgramId(l.id), false, `Link-ID ist keine winget-ID: ${l.id}`);
  }
  eq(HAND_INSTALL.find((x) => x.key === "hand-sophos-connect")?.links.length, 0, "Sophos Connect ohne Knopf");
  eq(HAND_INSTALL.find((x) => x.key === "hand-starface")?.links.length, 2, "STARFACE mit zweitem Knopf (Versionsübersicht)");
  eq(HAND_INSTALL.every((x) => !x.text.includes("ß") && !x.name.includes("ß")), true, "„ss“ statt „ß“");
  eq(linksRs.includes("ß"), false, "links.rs: „ss“ statt „ß“");
}
