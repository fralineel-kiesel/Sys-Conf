// Layout-Regeln (v0.7.1): `.view` ist NUR der Seitencontainer und wird nie verschachtelt – npm test
// Hintergrund: In v0.7.0 hatten die Bereiche des Netz-Moduls selbst die Klasse `view`. Mit
// `margin: 0 auto` und `container: page / inline-size` wurden sie in der Flex-Spalte 0 px breit.
// Bereiche innerhalb einer Seite heissen `view-group`.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) { console.log("FAIL", msg, A, "!=", B); process.exitCode = 1; }
  else console.log("ok  ", msg);
};

/** Alle Klassen-Zuweisungen einer Datei, die das Wort `view` als eigene Klasse vergeben. */
export function viewClassUses(src: string): string[] {
  const hits: string[] = [];
  const hasView = (s: string) => s.split(/\s+/).includes("view");
  // h("…", { class: "view …" }), className = "…", auch mit ' und `
  for (const m of src.matchAll(/\b(?:class|className)\s*[:=]\s*(["'`])([^"'`]*)\1/g)) {
    if (hasView(m[2])) hits.push(m[0]);
  }
  // el.classList.add("view") / toggle("view", …)
  for (const m of src.matchAll(/classList\.(?:add|toggle)\(([^)]*)\)/g)) {
    for (const s of m[1].matchAll(/(["'`])([^"'`]*)\1/g)) if (hasView(s[2])) hits.push(m[0]);
  }
  return hits;
}

function filesIn(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...filesIn(p));
    else if (p.endsWith(".ts")) out.push(p);
  }
  return out;
}

// ---- Selbsttest der Erkennung -------------------------------------------------------------
{
  eq(viewClassUses(`h("section", { class: "view", "data-view": "x" })`).length, 1, "erkennt class: \"view\"");
  eq(viewClassUses(`h("div", { class: 'subview view-group' })`).length, 0, "subview/view-group sind erlaubt");
  eq(viewClassUses(`h("div", { class: \`card view\` })`).length, 1, "erkennt view als zweite Klasse");
  eq(viewClassUses(`el.className = "view";`).length, 1, "erkennt className =");
  eq(viewClassUses(`el.classList.add("on", "view");`).length, 1, "erkennt classList.add");
  eq(viewClassUses(`h("div", { "data-view": "view" })`).length, 0, "data-view zählt nicht");
}

// ---- Regel: keine Datei in einem Unterordner von src/views/ vergibt die Klasse `view` -------
{
  const root = "src/views";
  const sub = readdirSync(root).filter((n) => statSync(join(root, n)).isDirectory());
  const files = sub.flatMap((d) => filesIn(join(root, d)));
  eq(files.length > 20, true, `Unterordner von src/views/ gefunden (${files.length} Dateien)`);
  const bad = files.flatMap((f) => viewClassUses(readFileSync(f, "utf8")).map((h) => `${relative(".", f)}: ${h}`));
  eq(bad, [], "kein verschachteltes .view in src/views/*/");
}

// ---- Die sieben Netz-Bereiche sind view-group, data-view bleibt ------------------------------
{
  for (const [file, id] of [["actions", "actions"], ["tests", "tests"], ["tables", "tables"], ["lan", "lan"], ["wifi", "wifi"], ["traffic", "traffic"], ["tools", "tools"]]) {
    const src = readFileSync(`src/views/net/${file}.ts`, "utf8");
    eq(src.includes(`class: "view-group", "data-view": "${id}"`), true, `Netz → ${id}: view-group mit data-view`);
  }
}

// ---- CSS: view-group streckt sich (keine Auto-Ränder, kein Containment) ----------------------
{
  const css = readFileSync("src/styles.css", "utf8");
  const rule = css.match(/\n\.view-group\s*\{([^}]*)\}/);
  eq(Boolean(rule), true, ".view-group ist im Design-System definiert");
  const body = rule ? rule[1] : "";
  eq(/min-width:\s*0/.test(body), true, ".view-group: min-width 0");
  eq(/gap:\s*var\(--gap-block\)/.test(body), true, ".view-group: Abstand wie das Seitenraster");
  eq(/margin|container|max-width/.test(body), false, ".view-group: keine Zentrierung, kein Containment, keine Maximalbreite");
  eq(/\.view-group\s*>\s*:empty\s*\{\s*display:\s*none/.test(css), true, ".view-group: leere Kinder ausgeblendet");
}
