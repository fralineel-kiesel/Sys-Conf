// Bericht-Export: EIN Renderer für alle Module (reine Funktionen, von Node getestet:
// scripts/report.test.ts).
//
// Architektur (siehe CLAUDE.md): Jedes Modul liefert seine Daten als strukturierte
// Abschnitte (`ReportSection`) – dieser Exporter macht daraus HTML oder Text. Spätere
// Etappen (Temperaturen, Check-Ergebnisse) melden nur neue Abschnitte an
// (src/reportregistry.ts), am Exporter ändert sich nichts.
//
// Regeln:
// * Leere Werte werden nie zu leeren Zellen, sondern zu „nicht verfügbar“.
// * HTML: eine einzige Datei, eingebettetes CSS, kein JavaScript, keine externen
//   Ressourcen, alle Texte HTML-escaped, mit @media print druckbar.
// * Text: Überschriften mit ==, ausgerichtete Zeilen „Label: Wert“, Tabellen als Listen
//   (sauber in Ticketsysteme und Mails einfügbar, auch mit Proportionalschrift).
import { fmtDate, fmtDateTime } from "./format.ts";

export const REPORT_NA = "nicht verfügbar";

export interface ReportRow {
  label: string;
  value: string;
}

export interface ReportTable {
  title?: string;
  columns: string[];
  rows: string[][];
  /** Text, wenn die Tabelle leer ist */
  empty?: string;
}

export interface ReportSection {
  /** eindeutig, z. B. "system" */
  id: string;
  title: string;
  rows: ReportRow[];
  tables: ReportTable[];
  notes?: string[];
}

export interface ReportMeta {
  computerName: string;
  model: string;
  serial: string;
  createdAt: Date;
  version: string;
  admin: boolean;
}

export type ReportFormat = "html" | "text";

/** Leere Werte → „nicht verfügbar“ (nie eine leere Zelle im Bericht). */
export function cellText(v: string | null | undefined): string {
  const t = (v ?? "").trim();
  return t ? t : REPORT_NA;
}

export function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
}

/** Kopfzeilen (gleich in HTML und Text). */
function metaRows(m: ReportMeta): ReportRow[] {
  return [
    { label: "Computername", value: m.computerName },
    { label: "Modell", value: m.model },
    { label: "Seriennummer", value: m.serial },
    { label: "Erstellt am", value: fmtDateTime(m.createdAt) },
    { label: "Erstellt mit", value: `Sys-Conf ${m.version} (${m.admin ? "mit" : "ohne"} Adminrechte)` },
  ];
}

// ---------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------

function textRows(rows: ReportRow[]): string[] {
  const w = Math.max(0, ...rows.map((r) => r.label.length));
  return rows.map((r) => `${`${r.label}:`.padEnd(w + 1)} ${cellText(r.value).replace(/\s*\n\s*/g, ", ")}`);
}

/** Tabelle als Liste: erste Spalte als Titel, weitere als „Spalte: Wert“ (ohne Ausrichtung,
 *  damit es auch in Proportionalschrift sauber aussieht). */
function textTable(t: ReportTable): string[] {
  const out: string[] = [];
  if (t.title) out.push(`${t.title}:`);
  if (t.rows.length === 0) {
    out.push(`  ${t.empty ?? "keine Einträge"}`);
    return out;
  }
  for (const r of t.rows) {
    const [first, ...rest] = t.columns.map((_, i) => cellText(r[i]));
    const tail = rest.map((v, i) => `${t.columns[i + 1]}: ${v}`).join(" | ");
    out.push(`  - ${first}${tail ? ` | ${tail}` : ""}`);
  }
  return out;
}

export function renderText(meta: ReportMeta, sections: ReportSection[]): string {
  const title = `Sys-Conf – Bericht ${meta.computerName}`;
  const lines: string[] = [title, "=".repeat(title.length), "", ...textRows(metaRows(meta))];
  for (const s of sections) {
    lines.push("", `== ${s.title} ==`, "");
    if (s.rows.length) lines.push(...textRows(s.rows));
    for (const t of s.tables) {
      if (lines[lines.length - 1] !== "") lines.push("");
      lines.push(...textTable(t));
    }
    for (const n of s.notes ?? []) lines.push("", `Hinweis: ${n}`);
  }
  lines.push("", "--", `Erstellt mit Sys-Conf ${meta.version}`, "");
  return lines.join("\n");
}

// ---------------------------------------------------------------------------
// HTML
// ---------------------------------------------------------------------------

/** Eingebettetes CSS im Stil der App – gut lesbar und druckbar, ohne Webfonts. */
const CSS = `
:root{--text:#1d1d1d;--dim:#666;--line:#c4c4c4;--bg:#ececec;--card:#fff;--stripe:#edf3fe;--head:#f0f0f0;--accent:#3c78cc}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--text);font:13px/1.45 "Lucida Grande","Lucida Sans Unicode","Segoe UI",sans-serif}
main{max-width:980px;margin:0 auto;padding:24px}
header.top{display:flex;justify-content:space-between;align-items:flex-end;gap:16px;border-bottom:2px solid var(--accent);padding-bottom:8px;margin-bottom:16px}
h1{font-size:20px;margin:0}
.sub{color:var(--dim);font-size:12px}
section{background:var(--card);border:1px solid var(--line);border-radius:7px;padding:12px 16px;margin:0 0 14px;break-inside:avoid-page}
h2{font-size:12px;letter-spacing:.04em;text-transform:uppercase;color:#555;margin:0 0 8px}
h3{font-size:12px;color:#555;margin:12px 0 4px}
dl{display:grid;grid-template-columns:minmax(150px,max-content) 1fr;gap:3px 16px;margin:0}
dt{color:var(--dim)}dd{margin:0;overflow-wrap:break-word}
table{width:100%;border-collapse:collapse;font-size:12px;margin:2px 0 4px}
th{text-align:left;font-weight:normal;color:#555;background:var(--head);border-bottom:1px solid var(--line);padding:3px 6px}
td{padding:3px 6px;vertical-align:top;overflow-wrap:break-word}
tbody tr:nth-child(even){background:var(--stripe)}
.na{color:var(--dim)}
.note{color:var(--dim);font-size:12px;margin:8px 0 0}
footer{color:var(--dim);font-size:11px;text-align:center;margin-top:18px}
@media print{body{background:#fff;font-size:11px}main{max-width:none;padding:0}section{border-color:#999;border-radius:0}tbody tr:nth-child(even){background:#f3f3f3}header.top{border-color:#000}}
`.trim();

function htmlValue(v: string): string {
  const t = cellText(v);
  return t === REPORT_NA ? `<span class="na">${REPORT_NA}</span>` : escapeHtml(t).replace(/\n/g, "<br>");
}

function htmlRows(rows: ReportRow[]): string {
  if (!rows.length) return "";
  return `<dl>${rows.map((r) => `<dt>${escapeHtml(r.label)}</dt><dd>${htmlValue(r.value)}</dd>`).join("")}</dl>`;
}

function htmlTable(t: ReportTable): string {
  const title = t.title ? `<h3>${escapeHtml(t.title)}</h3>` : "";
  if (!t.rows.length) return `${title}<p class="note">${escapeHtml(t.empty ?? "keine Einträge")}</p>`;
  const head = `<thead><tr>${t.columns.map((c) => `<th>${escapeHtml(c)}</th>`).join("")}</tr></thead>`;
  const body = t.rows.map((r) => `<tr>${t.columns.map((_, i) => `<td>${htmlValue(r[i] ?? "")}</td>`).join("")}</tr>`).join("");
  return `${title}<table>${head}<tbody>${body}</tbody></table>`;
}

export function renderHtml(meta: ReportMeta, sections: ReportSection[]): string {
  const body = sections
    .map(
      (s) =>
        `<section id="${escapeHtml(s.id)}"><h2>${escapeHtml(s.title)}</h2>${htmlRows(s.rows)}${s.tables.map(htmlTable).join("")}${(s.notes ?? [])
          .map((n) => `<p class="note">${escapeHtml(n)}</p>`)
          .join("")}</section>`,
    )
    .join("\n");
  return `<!doctype html>
<html lang="de-CH">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escapeHtml(`Sys-Conf – Bericht ${meta.computerName}`)}</title>
<style>${CSS}</style>
</head>
<body>
<main>
<header class="top"><div><h1>${escapeHtml(meta.computerName)}</h1><div class="sub">${escapeHtml(cellText(meta.model))} · Seriennr. ${escapeHtml(cellText(meta.serial))}</div></div><div class="sub">Sys-Conf-Bericht · ${escapeHtml(fmtDateTime(meta.createdAt))}</div></header>
<section id="kopf"><h2>Bericht</h2>${htmlRows(metaRows(meta))}</section>
${body}
<footer>Erstellt mit Sys-Conf ${escapeHtml(meta.version)}</footer>
</main>
</body>
</html>
`;
}

export function render(format: ReportFormat, meta: ReportMeta, sections: ReportSection[]): string {
  return format === "html" ? renderHtml(meta, sections) : renderText(meta, sections);
}

/** Standardname: "Sys-Conf_<Computername>_<JJJJ-MM-TT>.html" bzw. ".txt".
 *  Zeichen, die in Dateinamen verboten sind, werden durch "_" ersetzt. */
export function reportFileName(computerName: string, date: Date, format: ReportFormat): string {
  const safe = computerName.replace(/[\\/:*?"<>|\u0000-\u001f]/g, "_").trim().slice(0, 60) || "PC";
  const d = fmtDate(date).split(".").reverse().join("-"); // 02.12.2026 → 2026-12-02
  return `Sys-Conf_${safe}_${d}.${format === "html" ? "html" : "txt"}`;
}

/** Abschnitte in der gewünschten Reihenfolge, nur die gewählten. */
export function pickSections(all: ReportSection[], chosen: string[]): ReportSection[] {
  return all.filter((s) => chosen.includes(s.id));
}
