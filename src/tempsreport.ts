// Berichtsabschnitt „Temperaturen“ und SMART-Tabellen für „Laufwerke“ (reine Funktionen,
// getestet in scripts/temps.test.ts). Der Exporter (report.ts) bleibt unverändert.
import { fmtDateTime } from "./format.ts";
import { valText } from "./infoutil.ts";
import type { ReportRow, ReportSection, ReportTable } from "./report.ts";
import {
  ataValueText,
  CPU_ADMIN_TEXT,
  CPU_ADMIN_TITLE,
  CPU_DRIVER_TEXT,
  FAN_HINT,
  fmtTemp,
  levelLabel,
  nvmeRows,
  sensorKey,
  ZONE_HINT,
  zoneLabel,
} from "./tempsutil.ts";
import type { SmartDetails, TempReading, TempsSnapshot } from "./temptypes";
import type { Val } from "./infotypes";

export type Stats = Record<string, { min: number | null; max: number | null } | undefined>;

const NA = "nicht verfügbar";

/** Grund eines fehlenden Werts (für die Hinweise). */
function why<T>(v: Val<T>): string {
  return v.s === "na" ? v.why : v.s === "admin" ? "nur mit Adminrechten" : v.s === "empty" ? "nicht hinterlegt" : "";
}

function tempCell(v: Val<TempReading>): [string, string] {
  return v.s === "ok" ? [fmtTemp(v.v.value), levelLabel(v.v.level)] : [NA, "–"];
}

function minMax(stats: Stats, key: string): [string, string] {
  const s = stats[key];
  return [s?.min != null ? fmtTemp(s.min) : "–", s?.max != null ? fmtTemp(s.max) : "–"];
}

/**
 * `session` = Zeitraum, in dem die Seite Temps offen war (Min/Max nur dann).
 * Alles, was fehlt, steht mit Grund in den Hinweisen.
 */
export function temperaturesSection(snap: TempsSnapshot, stats: Stats, session: { since: number; until: number | null } | null): ReportSection {
  const rows: string[][] = [];
  const notes: string[] = [];
  const missing = (label: string, v: Val<unknown>) => {
    const w = why(v);
    if (w) notes.push(`${label}: ${w}`);
  };

  if (snap.cpu) {
    const c = snap.cpu;
    const label = `Prozessor${c.tempLabel ? ` (${c.tempLabel})` : ""}`;
    rows.push([label, ...tempCell(c.temp), ...minMax(stats, sensorKey.cpu()), c.temp.s === "ok" ? "PawnIO" : "–"]);
    if (c.temp.s !== "ok")
      notes.push(c.needsDriver ? `Prozessor: ${CPU_DRIVER_TEXT}` : c.temp.s === "admin" ? `Prozessor: ${CPU_ADMIN_TITLE}. ${CPU_ADMIN_TEXT}` : `Prozessor: ${why(c.temp) || NA}`);
    if (c.tempNote) notes.push(`Prozessor: ${c.tempNote}`);
  }
  if (snap.gpus) {
    if (snap.gpus.s === "ok") {
      snap.gpus.v.forEach((g, i) => {
        const src = g.source === "nvml" ? "NVIDIA-Treiber (NVML)" : g.source === "windows" ? "Windows (Grafikkern)" : "–";
        rows.push([`Grafik: ${g.name}`, ...tempCell(g.temp), ...minMax(stats, sensorKey.gpu(i, g.name)), src]);
        missing(`Grafik ${g.name}`, g.temp);
      });
    } else missing("Grafik", snap.gpus);
  }
  if (snap.drives) {
    if (snap.drives.s === "ok") {
      for (const d of snap.drives.v) {
        const name = `Laufwerk ${d.index}: ${valText(d.model)}`;
        const src = d.temp.s === "ok" ? (d.temp.v.limits.source === "device" ? "Laufwerk (eigene Schwellen)" : "Laufwerk") : "–";
        rows.push([name, ...tempCell(d.temp), ...minMax(stats, sensorKey.drive(d.index)), src]);
        missing(`Laufwerk ${d.index}`, d.temp);
      }
    } else missing("Laufwerke", snap.drives);
  }
  const zones = snap.zones?.s === "ok" ? snap.zones.v : [];
  for (const z of zones) rows.push([zoneLabel(z.name), fmtTemp(z.value), "ohne Bewertung", ...minMax(stats, sensorKey.zone(z.name)), "ACPI (Hersteller)"]);
  if (zones.length) notes.push(`ACPI-Zonen: ${ZONE_HINT}`);
  notes.push(FAN_HINT);
  notes.push(
    session
      ? `Min/Max seit dem Öffnen der Seite Temps (${fmtDateTime(new Date(session.since))}${session.until ? ` bis ${fmtDateTime(new Date(session.until))}` : ""}).`
      : "Min/Max: nicht erfasst – die Seite Temps war in dieser Sitzung nicht offen. Die Werte sind eine Einzelmessung.",
  );

  const table: ReportTable = {
    title: "Sensoren (Momentaufnahme)",
    columns: ["Sensor", "Temperatur", "Status", "Min", "Max", "Quelle"],
    rows,
    empty: "Keine Temperatursensoren gefunden.",
  };
  return { id: "temps", title: "Temperaturen", rows: [], tables: [table], notes };
}

/** SMART eines Laufwerks als Tabelle für den Abschnitt „Laufwerke“ (null = nichts zu zeigen). */
export function smartTable(index: number, model: string, v: Val<SmartDetails>): { table: ReportTable | null; note: string | null } {
  const title = `SMART – Laufwerk ${index} (${model})`;
  if (v.s !== "ok") return { table: null, note: `${title}: ${NA}${why(v) ? ` – ${why(v)}` : ""}` };
  const d = v.v;
  if (d.nvme) {
    const rows: ReportRow[] = nvmeRows(d.nvme);
    return { table: { title, columns: ["Angabe", "Wert"], rows: rows.map((r) => [r.label, r.value]) }, note: marksNote(title, d) };
  }
  const attrs = d.ata ?? [];
  return {
    table: {
      title,
      columns: ["ID", "Attribut", "Rohwert", "Markierung"],
      rows: attrs.map((a) => [String(a.id), a.name, ataValueText(a), a.mark === "err" ? "rot" : a.mark === "warn" ? "gelb" : "–"]),
      empty: "Das Laufwerk meldet keines der angezeigten Attribute.",
    },
    note: marksNote(title, d),
  };
}

function marksNote(title: string, d: SmartDetails): string | null {
  return d.marks.length ? `${title}: ${d.marks.map((m) => m.text).join(" ")}` : null;
}
