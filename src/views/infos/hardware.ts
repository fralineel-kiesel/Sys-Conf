// Infos → Hardware: Prozessor, Arbeitsspeicher (mit Riegeln), Grafik, Bildschirme.
import { fmtBytes, fmtDate, fmtMb, fmtNumber } from "../../format";
import { baseClockText, cacheText, coresText, memoryTypeOf, ok, slotsText, speedText, valText, virtualizationLabel } from "../../infoutil";
import type { Display, Gpu, HardwareInfo, MemModule } from "../../infotypes";
import { h, replaceChildren } from "../../ui/dom";
import { badge, copyable, kvRow, panel, progress, table, valView } from "../../ui/widgets";
import { lazyTab, wide, type TabView } from "./common";

/** Grafikspeicher: integriert → „geteilt“ (+ reservierter Teil), sonst die Grösse. */
export function gpuMemoryText(g: Gpu): string {
  const mem = ok(g.memory);
  if (g.shared) return mem ? `geteilt (${fmtBytes(mem)} reserviert)` : "geteilt";
  return valText(g.memory, fmtBytes);
}

function gpuBlock(g: Gpu): HTMLElement[] {
  const driver = [ok(g.driverVersion), g.driverDate.s === "ok" ? `vom ${fmtDate(g.driverDate.v)}` : null].filter(Boolean).join(" ");
  return [
    h(
      "div",
      { class: "sub-head" },
      copyable(g.name),
      g.basicDriver ? badge("Kein Hersteller-Treiber", "warn", "Es läuft nur der Microsoft-Basistreiber: kein richtiges Bild, keine Beschleunigung. Treiber des Herstellers installieren.") : null,
    ),
    kvRow("Treiber", driver ? copyable(driver, driver) : valView(g.driverVersion)),
    kvRow("Anbieter", valView(g.provider, { copy: false })),
    kvRow("Grafikspeicher", h("span", {}, gpuMemoryText(g))),
  ];
}

function displayRows(list: Display[]): HTMLElement {
  return table(
    [
      { title: "Bildschirm", width: "minmax(0, 2fr)", cell: (d: Display) => h("span", {}, d.name, d.primary ? badge("Primär") : null) },
      { title: "Auflösung", width: "minmax(0, 1.2fr)", cell: (d) => `${d.width} × ${d.height}` },
      { title: "Frequenz", width: "minmax(0, 0.8fr)", cell: (d) => (d.hz ? `${d.hz} Hz` : h("span", { class: "dim" }, "–")) },
      { title: "Skalierung", width: "minmax(0, 0.8fr)", cell: (d) => (d.scale ? `${d.scale} %` : h("span", { class: "dim" }, "–")) },
    ],
    list,
    "Keine Bildschirme gefunden.",
  );
}

function moduleRows(list: MemModule[]): HTMLElement {
  const dash = () => h("span", { class: "dim" }, "–");
  return table(
    [
      { title: "Steckplatz", width: "minmax(0, 1.4fr)", cell: (m: MemModule) => h("span", {}, m.slot, m.soldered ? badge("verlötet", "plain", "Fest auf der Hauptplatine – nicht austauschbar oder erweiterbar") : null) },
      { title: "Grösse", width: "minmax(0, 0.7fr)", cell: (m) => (m.sizeMb > 0 ? fmtMb(m.sizeMb) : h("span", { class: "dim" }, "leer")) },
      { title: "Typ", width: "minmax(0, 1fr)", cell: (m) => (m.sizeMb > 0 ? [m.kind, m.form].filter(Boolean).join(" · ") || dash() : dash()) },
      { title: "Takt", width: "minmax(0, 1.2fr)", cell: (m) => (m.sizeMb > 0 ? speedText(m) : dash()) },
      { title: "Hersteller", width: "minmax(0, 1fr)", cell: (m) => (m.sizeMb > 0 ? valView(m.manufacturer) : dash()) },
      { title: "Teilenummer", width: "minmax(0, 1.4fr)", cell: (m) => (m.sizeMb > 0 ? valView(m.partNumber, { breakable: true }) : dash()) },
    ],
    list,
  );
}

export function createHardware(): TabView {
  const body = h("div", { class: "panel-grid" });
  const el = h("div", { class: "subview", "data-view": "info-hardware" }, body);

  const render = (d: HardwareInfo) => {
    const c = d.cpu;
    const virt = valView(c.virtualization, { fmt: virtualizationLabel, copy: false });
    if (c.virtualization.s === "ok" && c.virtualization.v === "hypervisor") {
      virt.title = "Ein Hypervisor läuft bereits (z. B. Hyper-V, WSL 2 oder Speicher-Integrität) – die Virtualisierung ist also im BIOS eingeschaltet.";
    }
    const clock = h("span", { title: "Laut Firmware/Windows. Im Betrieb taktet der Prozessor je nach Last höher oder tiefer." }, baseClockText(c));
    const cpu = panel(
      "PROZESSOR",
      {},
      kvRow("Name", valView(c.name)),
      kvRow("Hersteller", valView(c.vendor, { copy: false })),
      kvRow("Kerne", h("span", { title: c.pCores !== null ? "P = Leistungskerne, E = Effizienzkerne" : undefined }, coresText(c))),
      kvRow("Basistakt", clock),
      kvRow("Cache", h("span", {}, cacheText(c))),
      kvRow("Virtualisierung", virt),
    );

    const m = d.memory;
    const mods = ok(m.modules);
    const kind = memoryTypeOf(mods);
    const used = ok(m.used);
    const usable = ok(m.usable);
    const usedRow =
      used !== undefined && usable
        ? h("span", { class: "meter" }, progress(used / usable, { label: "Belegt" }), h("span", { class: "meter-text" }, `${fmtBytes(used)} (${fmtNumber((used / usable) * 100)} %)`))
        : valView(m.used);
    const slots = slotsText(mods);
    const memory = panel(
      "ARBEITSSPEICHER",
      {},
      kvRow("Eingebaut", h("span", {}, valText(m.installed, fmtBytes), kind ? h("span", { class: "dim" }, ` ${kind}`) : null)),
      kvRow("Nutzbar", valView(m.usable, { fmt: fmtBytes, copy: false })),
      kvRow("Belegt", usedRow),
      kvRow("Verfügbar", valView(m.available, { fmt: fmtBytes, copy: false })),
      kvRow("Steckplätze", slots ? h("span", {}, slots) : valView(m.modules)),
    );

    const gpus = panel("GRAFIK", {}, ...(d.gpus.s === "ok" ? (d.gpus.v.length ? d.gpus.v.flatMap(gpuBlock) : [h("p", { class: "dim" }, "Kein Grafikadapter gefunden.")]) : [kvRow("Grafik", valView(d.gpus))]));

    const displays = panel("BILDSCHIRME", {}, d.displays.s === "ok" ? displayRows(d.displays.v) : kvRow("Bildschirme", valView(d.displays)));

    const parts: HTMLElement[] = [cpu.el, memory.el];
    if (mods && mods.length) parts.push(wide(panel("SPEICHERRIEGEL", { right: slots ? [h("span", { class: "dim" }, slots)] : [] }, moduleRows(mods)).el));
    parts.push(gpus.el, displays.el);
    replaceChildren(body, ...parts);
  };

  return { el, ...lazyTab("hardware", render, body) };
}
