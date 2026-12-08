// Infos → Laufwerke: physische Laufwerke (mit Gesundheit nach Windows) und Volumes.
// Die Gesundheit kommt über einen eigenen, langsameren Befehl (PowerShell) und füllt
// sich nach. Netzlaufwerke werden nie abgefragt (ein getrenntes kann minutenlang blockieren).
import { fmtBytes } from "../../format";
import { info } from "../../infostore";
import { diskKindLabel, healthLabel, NA_TEXT, ok, usageKind, usagePercent, valText } from "../../infoutil";
import type { PhysicalDisk, StorageInfo, Volume } from "../../infotypes";
import { h, replaceChildren } from "../../ui/dom";
import { badge, clipValue, copyable, panel, progress, statusText, table, unavailable, valView } from "../../ui/widgets";
import { lazyTab, wide, type TabView } from "./common";
import { clearSmart, smartBlock } from "./smart";

/** Belegung 0..1, null = unbekannt (Netzlaufwerk, kein Datenträger) */
export function usageOf(v: Volume): number | null {
  const size = ok(v.size);
  const free = ok(v.free);
  return size && free !== undefined ? Math.min(1, Math.max(0, (size - free) / size)) : null;
}

/** Gesundheits-Zelle: wird geprüft … / Ergebnis / „nicht verfügbar“ (Grund im Tooltip).
 *  „wird geprüft …“ endet immer: das Laden hat ein Zeitlimit (infostore.ts, HEALTH_TIMEOUT_MS). */
function healthCell(d: PhysicalDisk): HTMLElement {
  const list = info.get("health");
  if (!list) {
    const err = info.error("health");
    if (err) return unavailable(`Gesundheit laut Windows: ${err}`);
    return h("span", { class: "dim" }, info.loading("health") ? "wird geprüft …" : NA_TEXT);
  }
  const l = healthLabel(list.find((x) => x.index === d.index)?.health);
  const el = statusText(l.kind, l.text);
  if (l.kind === "off") el.title = "Windows meldet für dieses Laufwerk keinen Gesundheitsstatus.";
  return el;
}

export function volumeMeter(v: Volume): HTMLElement {
  const u = usageOf(v);
  if (u === null) return h("span", { class: "dim" }, "–");
  const kind = usageKind(u);
  return h(
    "span",
    { class: "meter" },
    progress(u, { kind: kind === "ok" ? undefined : kind, label: `Belegung ${v.letter}` }),
    h("span", { class: `meter-text${kind === "ok" ? "" : ` tag-${kind}`}` }, `${usagePercent(u)} %`),
  );
}

export function createDrives(): TabView {
  const body = h("div", { class: "panel-grid" });
  const el = h("div", { class: "subview", "data-view": "info-drives" }, body);
  let current: StorageInfo | null = null;
  /** aufgeklappte SMART-Details (Laufwerksnummern) */
  const smartOpen = new Set<number>();

  const disksTable = (list: PhysicalDisk[]) =>
    table(
      [
        // Feste Spaltenregeln (Etappe 6): Modell und Seriennummer kürzen mit „…“ (voller Wert im
        // Tooltip, Klick kopiert), Typ/Kapazität/Gesundheit haben Mindestbreiten und werden nie überdeckt.
        { title: "Nr.", width: "4ch", align: "right", cell: (d: PhysicalDisk) => String(d.index) },
        { title: "Modell", width: "minmax(0, 2fr)", cell: (d) => valView(d.model, { clip: true }) },
        { title: "Typ", width: "minmax(9ch, 0.8fr)", cell: (d) => h("span", { class: "nowrap" }, diskKindLabel(d.kind)) },
        { title: "Kapazität", width: "minmax(8ch, 0.7fr)", cell: (d) => valView(d.size, { fmt: fmtBytes, copy: false }) },
        { title: "Seriennummer", width: "minmax(0, 1.5fr)", cell: (d) => valView(d.serial, { clip: true }) },
        { title: "Gesundheit", width: "minmax(15ch, 1fr)", cell: healthCell },
      ],
      list,
      "Keine Laufwerke gefunden.",
    );

  const volumesTable = (list: Volume[]) =>
    table(
      [
        {
          title: "Laufwerk",
          width: "minmax(0, 1fr)",
          cell: (v: Volume) =>
            h(
              "span",
              {},
              copyable(v.letter),
              v.system ? badge("System", "plain", "Hier ist Windows installiert") : null,
              v.kind === "network" ? badge("Netzlaufwerk", "plain", "Wird nicht abgefragt – ein getrenntes Netzlaufwerk könnte die Anzeige minutenlang blockieren.") : null,
              v.kind === "removable" ? badge("Wechseldatenträger") : null,
            ),
        },
        {
          title: "Bezeichnung",
          width: "minmax(0, 1.6fr)",
          cell: (v) => (v.remotePath ? clipValue(v.remotePath) : v.label.s === "empty" ? h("span", { class: "dim" }, "ohne Namen") : valView(v.label, { clip: true })),
        },
        { title: "Dateisystem", width: "minmax(0, 0.8fr)", cell: (v) => (v.kind === "network" ? h("span", { class: "dim" }, "–") : valView(v.fs, { copy: false })) },
        { title: "Grösse", width: "minmax(0, 0.8fr)", cell: (v) => (v.kind === "network" ? h("span", { class: "dim" }, "–") : valView(v.size, { fmt: fmtBytes, copy: false })) },
        { title: "Frei", width: "minmax(0, 0.8fr)", cell: (v) => (v.kind === "network" ? h("span", { class: "dim" }, "–") : valView(v.free, { fmt: fmtBytes, copy: false })) },
        { title: "Belegung", width: "minmax(0, 1.6fr)", cell: volumeMeter },
      ],
      list,
      "Keine Volumes gefunden.",
    );

  const render = (d: StorageInfo) => {
    current = d;
    const disks = panel("PHYSISCHE LAUFWERKE", {}, d.disks.s === "ok" ? disksTable(d.disks.v) : valView(d.disks));
    if (d.disks.s === "ok") {
      // SMART-Details: je Laufwerk aufklappbar, geladen erst beim Aufklappen
      for (const x of d.disks.v) {
        if (x.kind === "virtual") continue;
        disks.body.append(smartBlock(x, `Nr. ${x.index} ${ok(x.model) ?? ""}`.trim(), smartOpen));
      }
    }
    disks.body.append(h("p", { class: "info-note" }, "Gesundheit laut Windows. Temperatur, Verschleiss und Betriebsstunden stehen in den SMART-Details; live-Temperaturen im Modul Temps."));
    const volumes = panel("VOLUMES", {}, d.volumes.s === "ok" ? volumesTable(d.volumes.v) : valView(d.volumes));
    volumes.body.append(h("p", { class: "info-note" }, "Netzlaufwerke werden bewusst nicht abgefragt – ein getrenntes Netzlaufwerk könnte sonst alles minutenlang blockieren."));
    replaceChildren(body, wide(disks.el), wide(volumes.el));
    // Gesundheit (langsam) erst jetzt anstossen – die Tabelle steht schon
    if (!info.get("health") && !info.loading("health")) info.load("health").catch(() => {});
  };

  // Gesundheit eingetroffen (oder gescheitert) → Tabelle neu zeichnen
  info.onChange((k) => {
    if (k === "health" && current) render(current);
  });

  const tab = lazyTab("storage", render, body);
  return {
    el,
    open: tab.open,
    refresh: () => {
      clearSmart();
      tab.refresh();
      info.load("health", true).catch(() => {});
    },
  };
}

/** Text für Übersicht und Bericht: "312 von 476 GB" */
export function volumeUsedText(v: Volume): string {
  const size = ok(v.size);
  const free = ok(v.free);
  if (!size || free === undefined) return valText(v.size);
  return `${fmtBytes(size - free)} von ${fmtBytes(size)}`;
}
