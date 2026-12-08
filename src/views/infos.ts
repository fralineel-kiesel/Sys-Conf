// Modul „Infos“ (Etappe 1): Hard- und Software auslesen – ausschliesslich lesend.
// Oben die Reiter als Segmented Control: System · Hardware · Laufwerke · Akku · Software.
// „Akku“ erscheint nur auf Geräten mit Akku.
//
// * Daten werden erst beim Öffnen des Reiters geladen (lazy) und bleiben bis
//   „Aktualisieren“ (F5) im Speicher (infostore.ts) – im Hintergrund wird nie neu gelesen.
// * Tasten, solange das Modul offen ist: F1 System · F2 Hardware · F3 Laufwerke ·
//   F4 Akku · F6 Software (F5 bleibt „Aktualisieren“).
import { info } from "../infostore";
import { nav } from "../nav";
import { registerCommands } from "../registry";
import { registerReportSection } from "../reportregistry";
import { batterySection, drivesSection, hardwareSection, softwareSection, systemSection } from "../reportsections";
import { state } from "../state";
import { valText } from "../infoutil";
import { smartTable } from "../tempsreport";
import { loadSmart } from "./infos/smart";
import { h, prefs } from "../ui/dom";
import { pageHead, tabs } from "../ui/widgets";
import { createBattery } from "./infos/battery";
import type { TabView } from "./infos/common";
import { createDrives } from "./infos/drives";
import { createHardware } from "./infos/hardware";
import { createSoftware } from "./infos/software";
import { copySerial, createSystem } from "./infos/system";

export type InfoTab = "system" | "hardware" | "drives" | "battery" | "software";

export const INFO_NAV: { id: InfoTab; label: string; key: string; title: string }[] = [
  { id: "system", label: "System", key: "F1", title: "Gerät, Seriennummer, BIOS, TPM, Windows, Benutzer, Region" },
  { id: "hardware", label: "Hardware", key: "F2", title: "Prozessor, Arbeitsspeicher, Grafik, Bildschirme" },
  { id: "drives", label: "Laufwerke", key: "F3", title: "Laufwerke, Gesundheit, Volumes, Belegung" },
  { id: "battery", label: "Akku", key: "F4", title: "Akkuzustand, Kapazität, Ladezyklen" },
  { id: "software", label: "Software", key: "F6", title: "Installierte Programme" },
];

export interface InfosModule {
  el: HTMLElement;
  current(): InfoTab;
  show(tab: InfoTab): void;
  handleKey(key: string): boolean;
  /** „Aktualisieren“ (F5): den offenen Reiter neu lesen */
  refresh(): void;
  activate(): void;
  deactivate(): void;
}

export function createInfos(): InfosModule {
  const software = createSoftware();
  const views: Record<InfoTab, TabView> = {
    system: createSystem(),
    hardware: createHardware(),
    drives: createDrives(),
    battery: createBattery(),
    software,
  };
  const saved = prefs.get("infoTab", "system") as InfoTab;
  let current: InfoTab = saved in views ? saved : "system";
  let visible = false;
  /** null = noch unbekannt → Akku-Reiter vorerst ausblenden */
  let hasBattery: boolean | null = null;

  const navItems = () => INFO_NAV.filter((n) => n.id !== "battery" || hasBattery === true);
  const bar = h("div", {});
  const buildTabs = () => {
    const t = tabs(
      navItems().map((n) => ({ value: n.id, label: n.label, title: `${n.title} (${n.key})` })),
      current,
      (id) => show(id),
    );
    bar.replaceChildren(t.el);
    return t;
  };
  let tabBar = buildTabs();
  // Seitenkopf wie alle Module (Etappe 6) – Infos hatte vorher keinen
  const head = pageHead("info", "Infos", [h("span", {}, "Hard- und Software dieses Geräts, nur lesen. F5 liest den offenen Reiter neu.")], [], "blue");
  const el = h("section", { class: "view infos", "data-view": "infos" }, head, bar, ...Object.values(views).map((v) => v.el));

  function show(id: InfoTab): void {
    if (id === "battery" && hasBattery === false) id = "system";
    current = id;
    for (const [key, v] of Object.entries(views)) v.el.hidden = key !== id;
    tabBar.set(id);
    prefs.set("infoTab", id);
    if (visible) views[id].open();
  }

  /** Akku vorhanden? (schneller Aufruf) – entscheidet über den Reiter „Akku“. */
  const checkBattery = (force = false) =>
    info
      .load("batteryPresent", force)
      .then((b) => {
        if (b === hasBattery) return;
        hasBattery = b;
        tabBar = buildTabs();
        show(current);
      })
      .catch(() => {});

  registerCommands([
    ...INFO_NAV.map((n) => ({
      id: `page.infos.${n.id}`,
      title: `Infos: ${n.label}`,
      category: "SEITE" as const,
      hint: n.key,
      keywords: n.title,
      visible: () => n.id !== "battery" || hasBattery !== false,
      run: () => {
        nav.show("infos");
        show(n.id);
      },
    })),
    {
      id: "info.serial.copy",
      title: "Seriennummer kopieren",
      category: "AKTION" as const,
      keywords: "serial seriennr zwischenablage gerät",
      run: () => copySerial(),
    },
    {
      id: "info.software",
      title: "software <text>",
      category: "TOOL" as const,
      keywords: "programme installiert suchen filter",
      param: {
        keyword: "software",
        placeholder: "<text>",
        validate: (t: string) => (t.length > 100 ? "Der Suchtext ist zu lang (max. 100 Zeichen)." : null),
      },
      run: (text?: string) => {
        nav.show("infos");
        show("software");
        software.setFilter(text ?? "");
      },
    },
  ]);

  // Berichtsabschnitte des Moduls (Daten kommen aus demselben Zwischenspeicher)
  registerReportSection({ id: "system", title: "System", order: 10, defaultOn: true, build: async () => systemSection(await info.load("system"), state.windows) });
  registerReportSection({ id: "hardware", title: "Hardware", order: 20, defaultOn: true, build: async () => hardwareSection(await info.load("hardware")) });
  registerReportSection({
    id: "drives",
    title: "Laufwerke",
    order: 30,
    defaultOn: true,
    build: async () => {
      const [st, health] = await Promise.all([info.load("storage"), info.load("health").catch(() => null)]);
      // SMART je Laufwerk (gleicher Zwischenspeicher wie die aufklappbaren Details)
      const disks = (st.disks.s === "ok" ? st.disks.v : []).filter((d) => d.kind !== "virtual");
      const smart = await Promise.all(disks.map(async (d) => smartTable(d.index, valText(d.model), await loadSmart(d.index))));
      return drivesSection(st, health, smart);
    },
  });
  registerReportSection({
    id: "battery",
    title: "Akku",
    order: 40,
    defaultOn: true,
    available: () => info.load("batteryPresent").catch(() => false),
    build: async () => batterySection(await info.load("battery")),
  });
  registerReportSection({ id: "software", title: "Software", order: 60, defaultOn: false, build: async () => softwareSection(await info.load("software")) });

  show(current);

  return {
    el,
    current: () => current,
    show,
    handleKey(key) {
      const n = INFO_NAV.find((x) => x.key === key);
      if (!n || (n.id === "battery" && !hasBattery)) return false;
      show(n.id);
      return true;
    },
    refresh() {
      void checkBattery(true);
      views[current].refresh();
    },
    activate() {
      if (visible) return;
      visible = true;
      void checkBattery();
      views[current].open();
    },
    deactivate() {
      visible = false;
    },
  };
}
