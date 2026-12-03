// Test des CSS-Design-Systems (ohne Test-Framework): npm test
// * Alle Farben stehen als Variablen in :root – ausserhalb davon keine Farbwerte.
// * Wichtige Text-/Hintergrund-Paare haben genug Kontrast (WCAG: 4.5:1, gedimmt 3:1).
// * Keine Blur-Effekte und keine Animationen (Rücksicht auf schwache Hardware).
import { readFileSync } from "node:fs";
import { clampFont, contrast, FONT_DEFAULT, FONT_MAX, FONT_MIN } from "../src/design.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  if (a !== b) {
    console.log("FAIL", msg, JSON.stringify(a), "!=", JSON.stringify(b));
    process.exitCode = 1;
  } else console.log("ok  ", msg);
};

const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf-8").replace(/\/\*[\s\S]*?\*\//g, "");
const rootMatch = /:root\s*\{([\s\S]*?)\n\}/.exec(css);
const root = rootMatch?.[1] ?? "";
eq(root.length > 0, true, ":root gefunden");

const vars = new Map<string, string>();
for (const m of root.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) vars.set(m[1], m[2].trim());

// Pflicht-Variablen des Design-Systems
for (const name of [
  "--font", "--fs", "--window-bg", "--text", "--text-dim", "--link", "--card-bg", "--card-radius",
  "--chrome-bg", "--sidebar-bg", "--sel-bg", "--btn-bg", "--aqua-bg", "--tex-bg", "--statusbar-bg",
  "--ok-text", "--warn-text", "--err-text", "--dot-ok", "--dot-warn", "--dot-err", "--dot-off",
  "--wb-min-bg", "--wb-max-bg", "--wb-close-bg", "--progress-fill", "--table-stripe", "--graph-bar",
  "--sp-1", "--sp-2", "--sp-3", "--sp-4",
]) {
  eq(vars.has(name), true, `Variable ${name} vorhanden`);
}
eq(vars.get("--font")?.startsWith('"Lucida Grande", "Lucida Sans Unicode", "Segoe UI"'), true, "Schrift wie vorgegeben");
eq(vars.get("--fs"), `${FONT_DEFAULT}px`, "Grundgrösse = FONT_DEFAULT");

// Ausserhalb von :root: keine Farbwerte (#hex, rgb(), hsl()) – alles über var(--…)
const outside = css.replace(rootMatch?.[0] ?? "", "");
const colorHits = outside.match(/#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/g) ?? [];
eq(colorHits.length, 0, `keine Farbwerte ausserhalb von :root (${colorHits.slice(0, 3).join(", ")})`);

// Rücksicht auf schwache Hardware
eq(/(^|[^-])filter\s*:/.test(css), false, "kein filter (Blur)");
eq(/backdrop-filter/.test(css), false, "kein backdrop-filter");
eq(/@keyframes|animation\s*:/.test(css), false, "keine Animationen");

// Kontrast der wichtigsten Paare
const hex = (name: string) => {
  const v = vars.get(name) ?? "";
  if (!/^#[0-9a-f]{6}$/i.test(v)) throw new Error(`${name} ist keine #rrggbb-Farbe: ${v}`);
  return v;
};
const atLeast = (fg: string, bg: string, min: number) => {
  const c = contrast(hex(fg), hex(bg));
  eq(c >= min, true, `${fg} auf ${bg}: ${c.toFixed(2)}:1 (min. ${min}:1)`);
};
eq(Math.round(contrast("#000000", "#ffffff")), 21, "Formel: Schwarz/Weiss = 21:1");
for (const bg of ["--card-bg", "--window-bg"]) {
  for (const fg of ["--text", "--text-dim", "--text-muted", "--link", "--ok-text", "--warn-text", "--err-text"]) atLeast(fg, bg, 4.5);
  atLeast("--text-disabled", bg, 3);
}
atLeast("--ok-text", "--table-stripe", 4.5);
atLeast("--err-text", "--table-stripe", 4.5);
atLeast("--text", "--sidebar-bg", 4.5);
atLeast("--sidebar-head", "--sidebar-bg", 4.5);
atLeast("--sel-text", "--sel-border-bottom", 4.5);
atLeast("--aqua-text", "--sheet-info-fill", 4.5);
atLeast("--badge-admin-text", "--window-bg", 4.5);
atLeast("--badge-win11-text", "--window-bg", 4.5);
atLeast("--badge-warn-text", "--window-bg", 4.5);

// Schriftgrösse
eq(clampFont(5), FONT_MIN, "Schrift: Minimum");
eq(clampFont(99), FONT_MAX, "Schrift: Maximum");
eq(clampFont(12.4), 12, "Schrift: gerundet");
eq(clampFont(Number.NaN), FONT_DEFAULT, "Schrift: ungültig = Standard");
