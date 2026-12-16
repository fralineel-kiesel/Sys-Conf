// Tests der Etappe 7 (Finale): Browser, Temps kompakt, Update, Deinstallieren, Reparaturen – npm test
// Reine Funktionen werden direkt geprüft; Listen, die im Backend UND im Frontend stehen, werden
// als Text verglichen (wie in stage6.test.ts).
import { readFileSync } from "node:fs";
import { COMPACT_SIZE, compactCpu, compactDrive, compactGpu, compactKindFor, compactLevel, compactPollers, hasCompactButton, REASON_ADMIN, REASON_IGPU, REASON_PAWNIO } from "../src/compactutil.ts";
import { LATEST_API, MODE_FILE, NO_RELEASE } from "../src/update.ts";
import { appendOutput, countText, DISM_CMD, fmtSize, FOR_FINDING, fwEnableText, offerAtFinding, REPAIRS, SFC_CMD, tempAccountHint, tempCanRun, type FwPlan, type TempPreview } from "../src/repairutil.ts";
import { accountHint, confirmLabel, hasWork, pawnioHint, removeLines, resultTitle, staysLines, WINDOWS_STAYS, type UninstallPlan } from "../src/uninstallutil.ts";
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
  const w = otherAccountWarning("PC\\admin", "PC\\muster");
  eq(w.includes("PC\\admin") && w.includes("PC\\muster"), true, "Warnung nennt beide Konten");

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

// ---- 4. Sys-Conf entfernen --------------------------------------------------------------------
{
  const rs = read("../src-tauri/src/uninstall.rs");
  const api = read("../src/api.ts");
  const mock = read("../src/mock-uninstall.ts");
  const base: UninstallPlan = { mode: "installed", targets: [], removeRunValue: false, uninstaller: null, pawnio: null, backupOffered: false, stays: [], exitAfter: false };
  const data = { id: "data", label: "Datenordner", path: "C:\\U\\Roaming\\Sys-Conf", when: "now" as const };
  const web = { id: "webview", label: "Oberfläche", path: "C:\\U\\Local\\app.sysconf.desktop", when: "exit" as const };

  // Frontend schickt nur zwei Häkchen
  eq(/invoke<UninstallResult>\("uninstall_run", \{ pawnio, backup \}\)/.test(api), true, "uninstall_run nur mit zwei Häkchen (kein Pfad)");
  eq(/pub async fn uninstall_run\(app: tauri::AppHandle, pawnio: bool, backup: bool\)/.test(rs), true, "Backend nimmt nur bool an");
  eq(/invoke<UninstallPreview>\("uninstall_preview"\)/.test(api), true, "Vorschau ohne Argumente");
  // Feste Liste im Backend
  eq(rs.includes('pub const DATA_DIR: &str = "Sys-Conf";') && rs.includes('pub const WEBVIEW_DIR: &str = "app.sysconf.desktop";') && rs.includes('pub const TEMP_DIR: &str = "Sys-Conf";'), true, "feste Orte (Datenordner, WebView2, Temp)");
  eq(read("../src-tauri/tauri.conf.json").includes('"identifier": "app.sysconf.desktop"'), true, "WebView2-Ordner = identifier aus tauri.conf.json");
  eq(/cmd\.exe|powershell|MOVEFILE_DELAY_UNTIL_REBOOT|schtasks/i.test(rs.replace(/\/\/.*$/gm, "")), false, "kein cmd, PowerShell, Neustart-Löschen oder geplante Aufgabe (nur Code, ohne Kommentare)");
  eq(rs.includes("FILE_ATTRIBUTE_REPARSE_POINT") && rs.includes("symlink_metadata"), true, "Links/Junctions werden erkannt und nicht verfolgt");
  eq(/PAWNIO[\s\S]*?zuerst/i.test(rs) && rs.indexOf("uninstall_now()") < rs.indexOf("make_backup(&data.path)") && rs.indexOf("make_backup(&data.path)") < rs.indexOf("remove_tree(&t.path)"), true, "Reihenfolge: PawnIO → Sicherung → Löschen");

  // Texte
  eq(WINDOWS_STAYS.startsWith("Änderungen an Windows (Einstellungen, Modi, entfernte Apps, installierte Programme) bleiben."), true, "Hinweis „Änderungen an Windows bleiben“ wörtlich");
  eq(confirmLabel({ ...base, mode: "portable" }), "Spuren entfernen", "portabel: „Spuren entfernen“ (läuft weiter)");
  eq(confirmLabel({ ...base, mode: "installed", exitAfter: true }), "Entfernen und beenden", "installiert: „Entfernen und beenden“");
  eq(confirmLabel({ ...base, mode: "loose", exitAfter: false }), "Entfernen", "nur PawnIO (fremde Daten bleiben): kein „beenden“ im Knopf");
  eq(hasWork(base, false), false, "nichts vorhanden → nichts zu tun (Knopf aus)");
  const inst = { ...base, targets: [data, web], removeRunValue: true, uninstaller: "C:\\P\\uninstall.exe", pawnio: { defaultOn: true, bySysconf: true }, backupOffered: true, exitAfter: true };
  const lines = removeLines(inst, true);
  eq(lines[0].startsWith("PawnIO"), true, "PawnIO steht zuerst");
  eq(lines.some((l) => l.includes("beim Beenden")), true, "WebView2 erst beim Beenden – im Sheet gesagt");
  eq(lines[lines.length - 1].includes("Windows-Deinstaller"), true, "Deinstaller zuletzt");
  eq(removeLines(inst, false).some((l) => l.startsWith("PawnIO")), false, "Häkchen aus → PawnIO nicht in der Liste");
  const stays = staysLines(inst, true, "PC\\muster");
  eq(stays.some((l) => l.includes("Berichte")) && stays.some((l) => l.includes("Sicherungskopie")) && stays.some((l) => l.includes("PC\\muster")), true, "„Bleibt“: Berichte, Sicherung, andere Konten");
  eq(pawnioHint({ ...base, pawnio: { defaultOn: false, bySysconf: false } }, "X")?.includes("schon vor Sys-Conf da. X"), true, "fremdes PawnIO: Hinweis auf andere Programme");
  eq(accountHint({ plan: base, account: "PC\\admin", otherAccount: true, backupFiles: 0 })?.includes("PC\\admin"), true, "anderes Konto wird genannt");
  eq(accountHint({ plan: base, account: "PC\\a", otherAccount: null, backupFiles: 0 }), null, "unbekannt → kein Hinweis");
  eq(resultTitle({ outcome: "aborted", message: "", steps: [], stays: [], backupDir: null, exitAfter: false, mode: "installed" }), "Nichts entfernt", "Abbruch durch PawnIO → „Nichts entfernt“");
  // Mock-Texte = Rust
  for (const t of ["Erledigt. Beim Beenden löscht Sys-Conf die Daten der Oberfläche und startet dann den Windows-Deinstaller.", "Erledigt. Die Spuren auf diesem PC sind entfernt, der Stick ist unverändert."])
    eq(mock.includes(t) && rs.includes(t), true, `Ergebnistext Mock = Rust: ${t.slice(0, 40)} …`);
  for (const f of [rs, mock, read("../src/uninstallutil.ts"), read("../src/views/uninstall.ts")]) eq(f.includes("ß"), false, "„ss“ statt „ß“ (Entfernen)");
}

// ---- 5. Reparaturen -----------------------------------------------------------------------------
{
  const rs = read("../src-tauri/src/checks/repair.rs");
  const code = rs.split("#[cfg(test)]")[0].split("\n").filter((l) => !l.trim().startsWith("//")).join("\n");
  const api = read("../src/api.ts");

  // genau drei, Zuordnung TS = Rust
  const rustMap = [...rs.slice(rs.indexOf("pub const FOR_FINDING")).split("\n")[0].matchAll(/\("([^"]+)", RepairId::(\w+)\)/g)].map((m) => [m[1], m[2].toLowerCase()]);
  eq(rustMap, Object.entries(FOR_FINDING), "Befund → Reparatur: TS = Rust (genau drei)");
  eq(REPAIRS.map((r) => r.id), ["temp", "firewall", "sysfiles"], "nur die drei Reparaturen");
  eq(REPAIRS.map((r) => r.finding), Object.keys(FOR_FINDING), "Karte und Befund-Knöpfe passen zusammen");
  eq(offerAtFinding({ id: "firewall", status: "good" }), null, "Befund „gut“ → kein Knopf");
  eq(offerAtFinding({ id: "firewall", status: "problem" }), "firewall", "Befund „Problem“ → Knopf");
  eq(offerAtFinding({ id: "antivirus", status: "problem" }), null, "andere Befunde → kein Knopf");

  // Frontend schickt nur Häkchen
  eq(/invoke<TempResult>\("repair_temp_run", \{ ack, recycle \}\)/.test(api), true, "Temp: nur zwei Häkchen");
  eq(/invoke<FwResult>\("repair_firewall_run"\)/.test(api) && /invoke<SysfilesResult>\("repair_sysfiles_run"\)/.test(api), true, "Firewall und DISM/SFC ohne Argumente");
  eq(/pub async fn repair_temp_run\(ack: bool, recycle: bool\)/.test(rs) && rs.includes("if !ack {"), true, "Backend verlangt das Pflicht-Häkchen");

  // Temp-Regel
  eq(rs.includes("pub const MIN_AGE_DAYS: u64 = 7;"), true, "nur Dateien älter als 7 Tage");
  eq(code.includes("crate::uninstall::is_link(&m)") && /continue; \/\/ weder folgen noch löschen/.test(rs), true, "Links/Junctions weder folgen noch löschen");
  eq(code.includes('w.join("Temp")') && code.includes("if admin {"), true, "Windows-Temp nur mit Adminrechten");
  eq(code.includes("SHEmptyRecycleBinW") && code.includes("SHQueryRecycleBinW"), true, "Papierkorb über die Shell-API");
  const tp: TempPreview = { roots: [{ id: "user", label: "x", path: "C:\\T\\Temp", count: { files: 3, bytes: 10, truncated: false } }], recycle: { bytes: 5, items: 1 }, account: "PC\\admin", otherAccount: true, admin: false };
  eq(tempCanRun(tp, false, true), false, "ohne Pflicht-Häkchen kein Löschen");
  eq(tempCanRun(tp, true, false), true, "mit Häkchen und Dateien → Löschen");
  eq(tempCanRun({ ...tp, roots: [{ ...tp.roots[0], count: { files: 0, bytes: 0, truncated: false } }] }, true, false), false, "nichts zu tun → Knopf aus");
  eq(tempAccountHint(tp)?.includes("PC\\admin"), true, "anderes Konto: wessen Temp-Ordner");
  eq(countText({ files: 1834, bytes: 2_473_000_000, truncated: true }), "mindestens 1'834 Dateien · 2.3 GB", "Anzahl und Grösse de-CH");
  eq(fmtSize(734_000_000), "700.0 MB", "Grösse wie Rust fmt_bytes");

  // Firewall: nur einschalten
  eq((code.match(/put_FirewallEnabled\(/g) ?? []).length, 1, "genau eine Schreibstelle");
  eq(code.includes("put_FirewallEnabled(NET_FW_PROFILE_TYPE2(profile.bits()), VARIANT_TRUE)"), true, "geschrieben wird nur VARIANT_TRUE");
  eq(/VARIANT_FALSE/.test(code), false, "kein Codepfad zum Ausschalten");
  eq(code.includes("CoCreateInstance(&NetFwPolicy2"), true, "dokumentierte COM-API INetFwPolicy2");
  const fw: FwPlan = { offer: true, enable: ["private", "public"], reason: null, needsAdmin: false, profiles: [
    { profile: "domain", label: "Domänennetzwerk", state: "on" }, { profile: "private", label: "Privates Netzwerk", state: "off" }, { profile: "public", label: "Öffentliches Netzwerk", state: "off" } ] };
  eq(fwEnableText(fw), "Privates Netzwerk und Öffentliches Netzwerk", "Sheet nennt nur die ausgeschalteten Profile");

  // DISM/SFC: fest, nie Kill
  eq(rs.includes('pub const DISM_ARGS: &[&str] = &["/Online", "/Cleanup-Image", "/RestoreHealth"];') && rs.includes('pub const SFC_ARGS: &[&str] = &["/scannow"];'), true, "feste Argumente");
  eq(DISM_CMD, "Dism.exe /Online /Cleanup-Image /RestoreHealth", "Anzeige DISM = Rust");
  eq(SFC_CMD, "sfc.exe /scannow", "Anzeige SFC = Rust");
  eq(code.includes("sys.join(DISM_EXE)") && code.includes("sys.join(SFC_EXE)") && code.includes("GetSystemDirectoryW"), true, "Pfad aus System32 (nie PATH)");
  eq(/\.kill\(|TerminateProcess|cmd\.exe|powershell/i.test(code), false, "nie hart abbrechen, keine Shell");
  eq(code.includes("CREATE_NO_WINDOW"), true, "verstecktes Fenster");
  eq(appendOutput([], "a\r\nb 10%\rb 20%\rb 30%"), ["a", "b 30%"], "Fortschritt von DISM überschreibt die Zeile (\\r)");
  eq(appendOutput(["x"], "\n".repeat(400)).length, 300, "Ausgabe höchstens 300 Zeilen");

  for (const f of [rs, read("../src/repairutil.ts"), read("../src/views/checks/repair.ts"), read("../src/mock-repair.ts")]) eq(f.includes("ß"), false, "„ss“ statt „ß“ (Reparaturen)");
}
