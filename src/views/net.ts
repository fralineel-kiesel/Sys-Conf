// Modul „Netz“: alle Funktionen von Net-Conf. Oben ein Segmented Control mit den
// Bereichen (früher die Seiten F1–F9), darunter der Bereich.
//
// Tasten (nur solange das Netz-Modul offen ist – so bleiben die F-Tasten für
// spätere Module frei): F1 Adapter · F2 Aktionen · F3 Tests · F4 Tabellen ·
// F6 LAN · F7 WLAN · F8 Traffic · F9 Werkzeuge. Nochmal dieselbe Taste = nächster
// Unter-Reiter (z. B. F3: Ping → Traceroute → …), wie in Net-Conf.
import { nav } from "../nav";
import { registerCommands } from "../registry";
import { registerReportSection } from "../reportregistry";
import { networkSection } from "../reportsections";
import { state } from "../state";
import type { NetSection } from "../settings";
import { h, prefs } from "../ui/dom";
import { pageHead, tabs } from "../ui/widgets";
import { createActions } from "./net/actions";
import { createAdapters } from "./net/adapters";
import { createLan } from "./net/lan";
import { createTables } from "./net/tables";
import { createTests } from "./net/tests";
import { createTools } from "./net/tools";
import { createTraffic } from "./net/traffic";
import { createWifi } from "./net/wifi";

export const NET_NAV: { id: NetSection; label: string; key: string; title: string }[] = [
  { id: "adapters", label: "Adapter", key: "F1", title: "Adapter wie ipconfig /all, öffentliche IP" },
  { id: "actions", label: "Aktionen", key: "F2", title: "ipconfig, arp, nbtstat, netsh – feste Aktionen" },
  { id: "tests", label: "Tests", key: "F3", title: "Ping, Traceroute, DNS, Port, Health, Monitor" },
  { id: "tables", label: "Tabellen", key: "F4", title: "ARP- und Routing-Tabelle" },
  { id: "lan", label: "LAN", key: "F6", title: "LAN-Scanner und Wake-on-LAN" },
  { id: "wifi", label: "WLAN", key: "F7", title: "Verbindung, Netze, Kanäle, Profile" },
  { id: "traffic", label: "Traffic", key: "F8", title: "Live-Datenrate und Verbindungen" },
  { id: "tools", label: "Werkzeuge", key: "F9", title: "Subnetz-Rechner und IP-Profile" },
];

/** Bereich mit Timern: activate() beim Zeigen, deactivate() beim Verlassen. */
interface Lifecycle {
  activate(): void;
  deactivate?(): void;
}

export interface NetModule {
  el: HTMLElement;
  current(): NetSection;
  show(id: NetSection): void;
  /** F-Taste im Netz-Modul. true = behandelt. */
  handleKey(key: string): boolean;
  /** Modul wird sichtbar bzw. verlassen – Timer des Bereichs starten/stoppen */
  activate(): void;
  deactivate(): void;
}

export function createNet(onSectionChange: (id: NetSection) => void): NetModule {
  const tests = createTests();
  const tables = createTables();
  const lan = createLan();
  const wifi = createWifi();
  const traffic = createTraffic();
  const tools = createTools();
  const sections: Record<NetSection, HTMLElement> = {
    adapters: createAdapters(),
    actions: createActions(),
    tests: tests.el,
    tables: tables.el,
    lan: lan.el,
    wifi: wifi.el,
    traffic: traffic.el,
    tools: tools.el,
  };
  // Seiten mit Timern messen nur, solange sie sichtbar sind (WLAN 2 s, Traffic 1 s …)
  const lifecycle: Partial<Record<NetSection, Lifecycle>> = { tables, wifi, traffic };
  // Nochmal dieselbe F-Taste → nächster Unter-Reiter
  const nextTab: Partial<Record<NetSection, () => void>> = {
    tests: tests.next,
    lan: lan.next,
    traffic: traffic.next,
    tools: tools.next,
  };

  const saved = prefs.get("netSection", "adapters") as NetSection;
  let current: NetSection = saved in sections ? saved : "adapters";
  let visible = false;

  const bar = tabs(
    NET_NAV.map((n) => ({ value: n.id, label: n.label, title: `${n.title} (${n.key})` })),
    current,
    (id) => show(id),
  );
  // Seitenkopf wie alle Module (Etappe 6); die Bereiche aus Net-Conf bleiben unverändert
  const head = pageHead("globe", "Netz", [h("span", {}, "Adapter, Aktionen, Tests, Tabellen, LAN, WLAN, Traffic und Werkzeuge – F1 bis F9 wechseln den Bereich.")], [], "blue");
  const el = h("section", { class: "view net", "data-view": "net" }, head, bar.el, ...Object.values(sections));

  function show(id: NetSection): void {
    if (id !== current && visible) {
      lifecycle[current]?.deactivate?.();
      lifecycle[id]?.activate();
    }
    current = id;
    for (const [key, s] of Object.entries(sections)) s.hidden = key !== id;
    bar.set(id);
    prefs.set("netSection", id);
    onSectionChange(id);
  }

  registerCommands(
    NET_NAV.map((n) => ({
      id: `page.net.${n.id}`,
      title: `Netz: ${n.label}`,
      category: "SEITE" as const,
      hint: n.key,
      keywords: n.title,
      // über nav.show, damit auch Modul-Wechsel und Verlauf stimmen (siehe main.ts)
      run: () => nav.show(n.id),
    })),
  );

  // Bericht: vorhandene Adapterdaten (keine neue Abfrage, keine öffentliche IP)
  registerReportSection({ id: "network", title: "Netzwerk", order: 50, defaultOn: true, build: async () => networkSection(state.adapters) });

  show(current);

  return {
    el,
    current: () => current,
    show,
    handleKey(key) {
      const n = NET_NAV.find((x) => x.key === key);
      if (!n) return false;
      if (n.id === current && nextTab[n.id]) nextTab[n.id]!();
      else nav.show(n.id);
      return true;
    },
    activate() {
      if (visible) return;
      visible = true;
      lifecycle[current]?.activate();
    },
    deactivate() {
      if (!visible) return;
      visible = false;
      lifecycle[current]?.deactivate?.();
    },
  };
}
