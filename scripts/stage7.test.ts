// Tests der Etappe 7 (Finale): Browser, Temps kompakt, Update, Deinstallieren, Reparaturen – npm test
// Reine Funktionen werden direkt geprüft; Listen, die im Backend UND im Frontend stehen, werden
// als Text verglichen (wie in stage6.test.ts).
import { readFileSync } from "node:fs";
import { COMPACT_SIZE, compactCpu, compactDrive, compactGpu, compactKindFor, compactLevel, compactPollers, hasCompactButton, REASON_ADMIN, REASON_IGPU, REASON_PAWNIO } from "../src/compactutil.ts";
import { LATEST_API, MODE_FILE, NO_RELEASE } from "../src/update.ts";
import { otherAccountWarning, splitPrograms, USER_SCOPE_TEXT, validProgramId } from "../src/setuputil.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) { console.log("FAIL", msg, A, "!=", B); process.exitCode = 1; }
  else console.log("ok  ", msg);
};
const read = (p: string) => readFileSync(new URL(p, import.meta.url), "utf-8");

// ---- 1. Browser ---------------------------------------------------------------------------
{
  const wingetRs = read("../src-tauri/src/setup/winget.rs");
  const curated = wingetRs.slice(wingetRs.indexOf("pub const CURATED"), wingetRs.indexOf("pub const ALIASES"));
  const rows = [...curated.matchAll(/Program \{ id: "([^"]+)".*?group: Group::(\w+), link: (?:None|Some\("([^"]+)"\)), scope: Scope::(\w+) \}/g)].map((m) => ({ id: m[1], group: m[2], link: m[3] ?? null, scope: m[4] }));
  const browsers = rows.filter((r) => r.group === "Browser").map((r) => r.id);
  eq(browsers, ["Google.Chrome", "Mozilla.Firefox.de", "MullvadVPN.MullvadBrowser", "ImputNet.Helium", "Vivaldi.Vivaldi", "Brave.Brave", "DuckDuckGo.DesktopBrowser"], "Browser-IDs in der festen Reihenfolge");
  eq(rows.findIndex((r) => r.group === "Other") === browsers.length, true, "Browser stehen vor den übrigen Programmen");
  eq(rows.some((r) => r.id === "Mozilla.Firefox"), false, "englische Firefox-ID nicht mehr in der Liste (keine Doppel)");
  eq(new Set(rows.map((r) => r.id.toLowerCase())).size, rows.length, "keine doppelten IDs");
  for (const id of browsers) eq(validProgramId(id), true, `ID-Regel gilt: ${id}`);
  eq(/\("Mozilla\.Firefox", "Mozilla\.Firefox\.de"\)/.test(wingetRs), true, "Alias Mozilla.Firefox → Mozilla.Firefox.de (alte Presets installieren Deutsch)");

  // Mock = Backend (IDs, Gruppe, Link, Scope)
  const mock = read("../src/mock-setup.ts");
  const mockRows = [...mock.slice(mock.indexOf("export const MOCK_PROGRAMS"), mock.indexOf("const installed =")).matchAll(/\{ id: "([^"]+)".*?group: "(\w+)", link: (?:null|"([^"]+)"), scope: "(\w+)" \}/g)].map((m) => ({ id: m[1], group: m[2], link: m[3] ?? null, scope: m[4] }));
  eq(mockRows, rows.map((r) => ({ ...r, group: r.group.toLowerCase(), scope: r.scope.toLowerCase() })), "Mock-Programme = Backend (inkl. Gruppe, Herstellerseite, Scope)");

  // Herstellerseiten: jede Link-ID steht in links.rs, nur https
  const linksRs = read("../src-tauri/src/links.rs");
  const rustLinks = new Map([...linksRs.slice(linksRs.indexOf("pub const LINKS"), linksRs.indexOf("pub fn url_for")).matchAll(/Link \{ id: "([^"]+)", url: "([^"]+)" \}/g)].map((m) => [m[1], m[2]]));
  for (const r of rows.filter((x) => x.group === "Browser")) {
    eq(r.link !== null && rustLinks.has(r.link), true, `Herstellerseite in links.rs: ${r.id} → ${r.link}`);
    eq((rustLinks.get(r.link ?? "") ?? "").startsWith("https://"), true, `Herstellerseite nur https: ${r.id}`);
  }
  eq(rows.filter((x) => x.group === "Other").every((x) => x.link === null), true, "übrige Programme ohne Herstellerseite");
  eq(rustLinks.get("vendor-firefox"), "https://www.firefox.com/de/", "Firefox: Ziel der Weiterleitung von mozilla.org/de/firefox");

  // Hinweise laut Vorgabe
  eq(wingetRs.includes('MULLVAD_NOTE: &str = "Wird nur für das aktuelle Konto installiert"'), true, "Mullvad-Hinweis");
  eq(wingetRs.includes('HELIUM_NOTE: &str = "Junges Projekt (Version 0.x)"'), true, "Helium-Hinweis");
  eq(USER_SCOPE_TEXT, "Wird nur für das aktuelle Konto installiert", "Abzeichen-Text = Mullvad-Hinweis (kein doppelter Hinweis)");
  eq(rows.find((r) => r.id === "Google.Chrome")?.scope, "Machine", "Chrome für alle Konten (wix, Scope machine)");
  eq(rows.find((r) => r.id === "MullvadVPN.MullvadBrowser")?.scope, "User", "Mullvad nur Scope user");

  // 0x8A150011: Text laut Vorgabe, nie --ignore-security-hash/--force
  eq(
    wingetRs.includes('HASH_MISMATCH_TEXT: &str = "Die Datei beim Hersteller passt nicht zur Prüfsumme in winget, meist weil gerade eine neue Version erschienen ist. Nicht installiert. Später erneut versuchen oder von der Herstellerseite laden.";'),
    true,
    "Meldung bei 0x8A150011 wörtlich",
  );
  eq(/0x8A15_0011 => \(Failed, HASH_MISMATCH_TEXT\)/.test(wingetRs), true, "0x8A150011 → Hash-Text");
  const forbidden = wingetRs.slice(wingetRs.indexOf("pub const FORBIDDEN"), wingetRs.indexOf("pub fn build_args"));
  eq(forbidden.includes('"--ignore-security-hash"') && forbidden.includes('"--force"'), true, "Verbotsliste enthält --ignore-security-hash und --force");
  const allowed = wingetRs.slice(wingetRs.indexOf("pub const ALLOWED_FLAGS"), wingetRs.indexOf("/// Niemals"));
  eq(allowed.includes("ignore") || allowed.includes("force"), false, "keine neuen winget-Argumente");

  // Gruppe Browser oben, anderes Konto
  const split = splitPrograms([{ id: "a", group: "other" }, { id: "b", group: "browser" }, { id: "c" }]);
  eq([split.browsers.map((x) => x.id), split.others.map((x) => x.id)], [["b"], ["a", "c"]], "Browser getrennt, Rest bleibt in der Reihenfolge");
  const w = otherAccountWarning("PC\\admin", "PC\\lino");
  eq(w.includes("PC\\admin") && w.includes("PC\\lino"), true, "Warnung nennt beide Konten");

  // Jede neue ID ist in docs/einrichten-quellen.md belegt
  const docs = read("../docs/einrichten-quellen.md");
  for (const id of browsers) eq(docs.includes(`\`${id}\``), true, `belegt in docs/einrichten-quellen.md: ${id}`);
  for (const f of [wingetRs, linksRs]) eq(f.includes("ß"), false, "„ss“ statt „ß“");
}

// ---- 2. Temps im Kompaktmodus ----------------------------------------------------------------
{
  eq(compactKindFor("temps"), "temps", "Kompakt aus Temps → Temperaturen");
  for (const m of ["net", "overview", "infos", "checks", "power", "setup", "settings", null]) eq(compactKindFor(m), "net", `Kompakt aus ${m} → Netz`);
  eq(["net", "temps", "infos"].map(hasCompactButton), [true, true, false], "Knopf „Kompakt“ nur in Netz und Temps");

  // Nie messen im versteckten/minimierten Kompaktfenster, nie beide gleichzeitig
  for (const kind of ["net", "temps"] as const) {
    eq(compactPollers({ compactOn: true, kind, hidden: true }), { net: false, temps: false }, `${kind}: Fenster versteckt → keine Abfrage`);
    eq(compactPollers({ compactOn: false, kind, hidden: false }), { net: false, temps: false }, `${kind}: Kompaktmodus aus → keine Abfrage`);
    const p = compactPollers({ compactOn: true, kind, hidden: false });
    eq(p.net && p.temps, false, `${kind}: Ping und Temperatur nie gleichzeitig`);
    eq(kind === "net" ? p.net : p.temps, true, `${kind}: sichtbar → nur diese Ansicht misst`);
  }
  const compactTs = read("../src/views/compact.ts");
  const compactTemps = read("../src/views/compact/temps.ts");
  eq(compactTs.includes('addEventListener("visibilitychange", sync)') && compactTs.includes("compactPollers("), true, "Kompakt-Host hält bei visibilitychange an (compactPollers)");
  eq(/setInterval/.test(compactTs + compactTemps), false, "kein setInterval im Kompaktmodus (setTimeout-Kette mit Generation)");
  eq(compactTemps.includes("tempsRelease"), true, "Kompakt-Temps gibt die Handles beim Anhalten frei");

  // Verlauf läuft weiter: Übergabe gross ↔ klein
  const store = read("../src/tempstore.ts");
  const main = read("../src/main.ts");
  eq(store.includes("handover()") && /if \(carry && session\)/.test(store), true, "tempstore: begin() nach handover() behält den Verlauf");
  eq((main.match(/temps\.handover\(\)/g) ?? []).length, 2, "main.ts übergibt den Verlauf in beide Richtungen");
  eq(compactTemps.includes("sensorKey.cpu()") && compactTemps.includes("sensorKey.drive(") && compactTemps.includes("sensorKey.gpu("), true, "gleiche Verlaufsschlüssel wie die Seite Temps");

  // Fenstergrösse: TS = Rust
  const desk = read("../src-tauri/src/desktop.rs");
  eq(desk.includes(`"temps" => (${COMPACT_SIZE.temps.w}.0, ${COMPACT_SIZE.temps.h}.0)`), true, "Grösse Temps TS = Rust");
  eq(desk.includes(`_ => (${COMPACT_SIZE.net.w}.0, ${COMPACT_SIZE.net.h}.0)`), true, "Grösse Netz TS = Rust");

  // Was zeigt die Ansicht? Gründe statt leerer Felder
  const lim = { warm: 80, hot: 90, source: "default" as const };
  const rd = (value: number, level: "ok" | "warm" | "hot" = "ok") => ({ value, limits: lim, level });
  const ok = <T,>(v: T) => ({ s: "ok" as const, v });
  const na = (why: string) => ({ s: "na" as const, why });
  const cpu = (temp: unknown, needsDriver = false) => ({ name: ok("CPU"), vendor: "intel", load: ok(5), clockMhz: ok(2000), temp, tempLabel: null, tempNote: null, needsDriver });
  const snap = (c: unknown, gpus: unknown, drives: unknown) => ({ cpu: c, gpus, drives, zones: null }) as never;
  eq(compactCpu(snap(cpu(na("x"), true), null, null)).reason, REASON_PAWNIO, "CPU ohne PawnIO → „PawnIO fehlt“");
  eq(compactCpu(snap(cpu(na("x"), true), null, null)).needsPage, true, "… mit Knopf zur normalen Ansicht");
  eq(compactCpu(snap(cpu({ s: "admin" }), null, null)).reason, REASON_ADMIN, "CPU ohne Adminrechte → „nur mit Adminrechten“");
  eq(compactCpu(snap(cpu(ok(rd(55))), null, null)).reading?.value, 55, "CPU-Wert");
  const gpu = (name: string, integrated: boolean, temp: unknown) => ({ name, vendor: "intel", source: "windows", integrated, basicDriver: false, temp, fanPercent: na(""), fanRpm: na(""), clockMhz: na(""), load: na(""), powerW: na("") });
  eq(compactGpu(snap(null, ok([gpu("Iris Xe", true, na("keine"))]), null)).reason, REASON_IGPU, "nur iGPU ohne Wert → „iGPU teilt Sensor mit CPU“");
  const two = compactGpu(snap(null, ok([gpu("UHD", true, ok(rd(50))), gpu("RTX", false, ok(rd(61)))]), null));
  eq([two.sub, two.key], ["RTX", "gpu:1:RTX"], "eigene Grafikkarte vor iGPU, Schlüssel wie auf der Seite");
  const drv = (index: number, temp: unknown) => ({ index, model: ok(`SSD ${index}`), kind: "ssd", temp });
  const d = compactDrive(snap(null, null, ok([drv(0, ok(rd(38))), drv(1, ok(rd(47, "ok"))), drv(2, na("USB"))])));
  eq([d.key, d.reading?.value, d.label], ["drive:1", 47, "Laufwerk (wärmstes)"], "wärmstes Laufwerk gewählt");
  eq(compactDrive(snap(null, null, ok([drv(0, na("USB"))]))).reading, null, "kein Laufwerk mit Temperatur → Grund");
  eq([compactLevel(rd(50)).word, compactLevel(rd(85, "warm")).word, compactLevel(rd(95, "hot")).word], [null, "warm", "heiss"], "Wort nur bei warm/heiss");
  for (const f of [read("../src/compactutil.ts"), compactTemps, compactTs]) eq(f.includes("ß"), false, "„ss“ statt „ß“ (Kompakt)");
}

// ---- 3. Update ---------------------------------------------------------------------------------
{
  const rs = read("../src-tauri/src/update.rs");
  const http = read("../src-tauri/src/http.rs");
  eq(rs.includes(`pub const API_URL: &str = "${LATEST_API}";`), true, "Backend fragt dieselbe Adresse ab (nur eigenes Repo)");
  eq(rs.includes(`pub const NO_RELEASE: &str = "${NO_RELEASE}";`), true, "404-Text „Noch kein Release veröffentlicht“ TS = Rust");
  eq(/pub const API_HOSTS: &\[&str\] = &\["api\.github\.com"\];/.test(rs), true, "API nur api.github.com");
  eq(/pub const DOWNLOAD_HOSTS: &\[&str\] = &\["github\.com", "objects\.githubusercontent\.com", "release-assets\.githubusercontent\.com"\];/.test(rs), true, "Download nur GitHub-Hosts");
  eq(rs.includes("pub const MAX_ASSET_BYTES: u64 = 100 * 1024 * 1024;"), true, "Grenze 100 MB");
  eq(/WINHTTP_OPTION_REDIRECT_POLICY_NEVER/.test(http), true, "Weiterleitungen prüft Sys-Conf selbst");
  eq(/create_new\(true\)/.test(rs) && rs.includes("MoveFileExW(a.as_ptr(), b.as_ptr(), MOVEFILE_WRITE_THROUGH)"), true, "nie überschreiben (create_new, MoveFileExW ohne REPLACE)");
  eq(rs.includes("ZoneId=3"), true, "Internet-Markierung Zone 3");
  eq(/ShellExecute|CreateProcess|Command::new/.test(rs), false, "update.rs startet nie ein Programm");
  // Frontend schickt nichts mit
  const api = read("../src/api.ts");
  eq(/invoke<UpdateDownloadResult>\("update_download"\)/.test(api), true, "update_download ohne Argumente");
  eq(/invoke<UpdateInfo>\("update_check"\)/.test(api), true, "update_check ohne Argumente");
  // CSP: das WebView fragt GitHub nicht mehr selbst ab
  eq(read("../src-tauri/tauri.conf.json").includes("api.github.com"), false, "api.github.com nicht mehr in der CSP");
  // Hinweise TS-Mock = Rust (zwei Sätze je Modus)
  const mock = read("../src/mock-tools.ts");
  for (const m of ["installed", "portable", "loose"] as const) {
    const re = new RegExp(`${m}: "([^"]+)"`);
    const t = mock.slice(mock.indexOf("const MOCK_HINT")).match(re)?.[1];
    eq(t !== undefined && rs.includes(t), true, `Ersetzen-Hinweis ${m}: Mock = Rust`);
    eq(MODE_FILE[m].length > 0, true, `Dateiart ${m} benannt`);
  }
  for (const f of [rs, http, read("../src/ui/updates.ts")]) eq(f.includes("ß"), false, "„ss“ statt „ß“ (Update)");
}
