// Infos → Akku (nur auf Geräten mit Akku sichtbar). Eine Karte je Akku plus Netzteil/Ladung.
import { fmtDuration, fmtNumber, fmtWh } from "../../format";
import { batteryRating, ok } from "../../infoutil";
import type { Battery, BatteryInfo } from "../../infotypes";
import { h, replaceChildren } from "../../ui/dom";
import { kvRow, panel, progress, statusText, valView } from "../../ui/widgets";
import { lazyTab, type TabView } from "./common";

/** Zustand gross + Balken + Einordnung (auch in der Übersicht verwendet). */
export function healthView(b: Battery): HTMLElement[] {
  const hl = ok(b.health);
  if (!hl) return [kvRow("Zustand", valView(b.health))];
  const r = batteryRating(hl.percent);
  const out: HTMLElement[] = [
    h("div", { class: "battery-big" }, h("span", { class: "serial-big" }, `${fmtNumber(hl.percent)} %`), statusText(r.kind, r.label)),
    progress(hl.percent / 100, { kind: r.kind === "ok" ? undefined : r.kind, label: "Akkuzustand" }),
    h("p", { class: "dim small" }, r.sentence),
  ];
  if (hl.capped) {
    out.push(h("p", { class: "info-note" }, "Die Voll-Ladekapazität liegt über der Designkapazität (neuer Akku oder frisch kalibriert) – angezeigt werden 100 %."));
  }
  return out;
}

function batteryCard(b: Battery, i: number, count: number): HTMLElement {
  const title = count > 1 ? `AKKU ${i + 1}` : "AKKU";
  const p = panel(
    title,
    {},
    ...healthView(b),
    kvRow("Designkapazität", valView(b.designMwh, { fmt: fmtWh, copy: false })),
    kvRow("Voll-Ladekapazität", valView(b.fullMwh, { fmt: fmtWh, copy: false })),
    kvRow("Ladezyklen", b.cycles.s === "ok" ? h("span", {}, fmtNumber(b.cycles.v)) : h("span", { class: "dim", title: "Viele Geräte zählen die Ladezyklen nicht." }, "nicht gemeldet")),
    kvRow("Chemie", valView(b.chemistry, { copy: false })),
    kvRow("Hersteller", valView(b.manufacturer)),
    kvRow("Bezeichnung", valView(b.name)),
    kvRow("Ladung", valView(b.chargePct, { fmt: (v) => `${v} %`, copy: false })),
  );
  return p.el;
}

export function createBattery(): TabView {
  const body = h("div", { class: "panel-grid" });
  const el = h("div", { class: "subview", "data-view": "info-battery" }, body);

  const render = (d: BatteryInfo) => {
    const power = panel(
      "STROM",
      {},
      kvRow("Netzteil", d.acOnline === null ? h("span", { class: "dim" }, "unbekannt") : h("span", {}, d.acOnline ? "angeschlossen" : "nicht angeschlossen", d.charging ? h("span", { class: "dim" }, " · lädt") : null)),
      kvRow("Ladezustand", d.chargePct === null ? h("span", { class: "dim" }, "unbekannt") : h("span", {}, `${d.chargePct} %`)),
      kvRow(
        "Restlaufzeit",
        d.remainingSec !== null ? h("span", { title: "Schätzung von Windows – hängt stark von der aktuellen Last ab." }, `ca. ${fmtDuration(d.remainingSec)}`) : h("span", { class: "dim" }, d.acOnline ? "– (am Netzteil)" : "wird geschätzt …"),
      ),
    );
    const cards = d.batteries.s === "ok" ? d.batteries.v.map((b, i, all) => batteryCard(b, i, all.length)) : [panel("AKKU", {}, kvRow("Akku", valView(d.batteries))).el];
    replaceChildren(body, ...cards, power.el);
  };

  return { el, ...lazyTab("battery", render, body) };
}
