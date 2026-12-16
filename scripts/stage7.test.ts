// Tests der Etappe 7 (Finale): Browser, Temps kompakt, Update, Deinstallieren, Reparaturen – npm test
// Reine Funktionen werden direkt geprüft; Listen, die im Backend UND im Frontend stehen, werden
// als Text verglichen (wie in stage6.test.ts).
import { readFileSync } from "node:fs";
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
