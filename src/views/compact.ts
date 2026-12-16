// Kompaktmodus: kleines Fenster (immer im Vordergrund) mit dem Wichtigsten auf einen Blick.
// Das Fenster selbst schaltet das Backend um (desktop.rs); hier ist nur der Inhalt.
//
// Zwei Ansichten mit Umschalter „Netz | Temps“ (Etappe 7):
//   Netz:  Hostname, primärer Adapter, IPv4, Gateway, DNS (Klick kopiert),
//          [ONLINE]/[OFFLINE] + Live-Ping zum Gateway und zu 1.1.1.1 (alle 2 s, Mini-Graph)
//   Temps: CPU, Grafik, wärmstes Laufwerk (views/compact/temps.ts)
//
// Gemessen wird NUR in der gezeigten Ansicht und nur, solange das Fenster sichtbar ist
// (compactPollers in compactutil.ts): minimiert/versteckt → kein Ping, keine Temperatur.
// Netz-Ping und Temperaturmessung laufen nie gleichzeitig.
import { backend } from "../api";
import { compactPollers, type CompactKind } from "../compactutil";
import { createCompactTemps } from "./compact/temps";
import { ipv4Dns, ipv4Gateway, maskToPrefix } from "../netutil";
import { LatencyScale } from "../pingscale";
import { onStateChange, primaryAdapter, state } from "../state";
import { copyText, h, replaceChildren } from "../ui/dom";
import { createLatencyGraph } from "../ui/latencygraph";
import { status } from "../ui/statusbar";
import { choice, copyable, kvRow, panel, tag, tbutton } from "../ui/widgets";

const INTERVAL_MS = 2000;
const INTERNET = "1.1.1.1";
const MAX_HISTORY = 150;

interface PingRow {
  el: HTMLElement;
  value: HTMLElement;
  history: (number | null)[];
  scale: LatencyScale;
  render(): void;
  push(v: number | null): void;
  reset(): void;
}

function pingRow(label: string): PingRow {
  const graph = createLatencyGraph({ mini: true, label: `Latenz ${label}` });
  const value = h("span", { class: "compact-ms" }, "–");
  const row: PingRow = {
    el: h("div", { class: "compact-ping" }, h("span", { class: "dim" }, label), value, graph.el),
    value,
    history: [],
    scale: new LatencyScale(),
    render: () => {
      row.scale.update(row.history.slice(-graph.capacity()));
      graph.render(row.history, row.scale.max);
    },
    push: (v) => {
      row.history.push(v);
      if (row.history.length > MAX_HISTORY) row.history.shift();
      value.textContent = v === null ? "×" : `${v < 1 ? "<1" : Math.round(v)} ms`;
      value.className = v === null ? "compact-ms tag-err" : "compact-ms";
      row.render();
    },
    reset: () => {
      row.history = [];
      row.scale.reset();
      value.textContent = "–";
      value.className = "compact-ms";
      row.render();
    },
  };
  return row;
}

export interface CompactView {
  el: HTMLElement;
  /** Kompaktmodus ein (Fenster ist klein) */
  activate(): void;
  deactivate(): void;
  /** Welche Ansicht? (beim Einschalten: nach dem offenen Modul) */
  setKind(kind: CompactKind): void;
  kind(): CompactKind;
}

export interface CompactHandlers {
  /** Knopf „Normal“ – zurück zum grossen Fenster */
  exit(): void;
  /** Umschalter Netz/Temps im kleinen Fenster (das Backend passt die Fenstergrösse an) */
  kindChanged(kind: CompactKind): void;
  /** Zur normalen Seite Temps (z. B. PawnIO fehlt) */
  openTemps(): void;
}

/** Fusszeile einer Ansicht: Umschalter Netz/Temps links, Aktionen + „Normal“ rechts. */
function footer(kind: CompactKind, onKind: (k: CompactKind) => void, onExit: () => void, ...actions: HTMLElement[]): { el: HTMLElement; set(k: CompactKind): void } {
  const sw = choice<CompactKind>(
    [
      { value: "net", label: "Netz", title: "Netz: Adresse und Live-Ping" },
      { value: "temps", label: "Temps", title: "Temperaturen: CPU, Grafik, Laufwerk" },
    ],
    kind,
    onKind,
    { small: true },
  );
  const exitBtn = tbutton("Normal", { small: true, title: "Zurück zur normalen Ansicht (vorherige Grösse und Position)", onclick: onExit });
  return { el: h("div", { class: "compact-actions row-actions" }, sw.el, h("span", { class: "spacer" }), ...actions, exitBtn), set: sw.set };
}

export function createCompact(handlers: CompactHandlers): CompactView {
  let kind: CompactKind = "net";
  let on = false;
  const pick = (k: CompactKind) => {
    if (k === kind) return;
    setKind(k);
    handlers.kindChanged(k);
  };
  const copyBtn = tbutton("IPv4 kopieren", { small: true, onclick: () => void copyIpv4() });
  const netFoot = footer("net", pick, handlers.exit, copyBtn);
  const tempsFoot = footer("temps", pick, handlers.exit);
  const tempsView = createCompactTemps(tempsFoot.el, handlers.openTemps);

  const statusTag = h("span", {});
  const body = h("div", { class: "kv-compact" });
  const gwRow = pingRow("Gateway");
  const netRow = pingRow(INTERNET);
  const p = panel("–", { right: [statusTag] }, body, gwRow.el, netRow.el, netFoot.el);
  const el = h("section", { class: "view compact-view", "aria-label": "Kompaktansicht" }, p.el, tempsView.el);

  let gateway: string | undefined;
  let lastInternet: boolean | null = null;
  let lastGateway: boolean | null = null;

  const ipv4 = () => primaryAdapter()?.ipv4[0]?.address;

  async function copyIpv4(): Promise<void> {
    const v = ipv4();
    if (!v) return status("Keine IPv4-Adresse vorhanden", "error");
    if (await copyText(v)) status(`kopiert: ${v}`, "ok");
  }

  function renderStatus(): void {
    const a = primaryAdapter();
    let text = "[…]";
    let kind: "ok" | "err" | "dim" = "dim";
    let title = "noch keine Messung";
    if (!a) {
      [text, kind, title] = ["[OFFLINE]", "err", "Kein verbundener Adapter mit Gateway"];
    } else if (lastInternet === true) {
      [text, kind, title] = ["[ONLINE]", "ok", `${INTERNET} antwortet`];
    } else if (lastInternet === false) {
      [text, kind, title] = ["[OFFLINE]", "err", lastGateway ? `Gateway antwortet, ${INTERNET} nicht` : `${INTERNET} antwortet nicht`];
    }
    replaceChildren(statusTag, tag(text, kind));
    statusTag.title = title;
  }

  function render(): void {
    const a = primaryAdapter();
    const v4 = a?.ipv4[0];
    const prefix = v4 ? maskToPrefix(v4.subnetMask) : null;
    const gw = ipv4Gateway(a);
    if (gw !== gateway) {
      gateway = gw;
      gwRow.reset(); // anderes Gateway → alter Verlauf passt nicht mehr
    }
    const dns = ipv4Dns(a);
    p.title.textContent = a ? a.name : "kein Netz";
    replaceChildren(
      body,
      kvRow("Host", state.hostname ? copyable(state.hostname) : "…"),
      kvRow("IPv4", v4 ? h("span", { class: "row-actions" }, copyable(v4.address), prefix !== null ? h("span", { class: "dim" }, `/${prefix}`) : null) : h("span", { class: "dim" }, "–")),
      kvRow("Gateway", gw ? copyable(gw) : h("span", { class: "dim" }, "–")),
      kvRow("DNS", dns.length ? h("span", { class: "row-actions" }, ...dns.slice(0, 2).map((d) => copyable(d))) : h("span", { class: "dim" }, "–")),
    );
    copyBtn.disabled = !v4;
    renderStatus();
  }

  // --- Live-Ping (nur solange aktiv) -------------------------------------------------
  let generation = 0;

  async function tick(gen: number): Promise<void> {
    const ping = (target: string | undefined) =>
      target
        ? backend
            .icmpPing(target, 1000)
            .then((r) => (r.status === "ok" ? r.rttMs : null))
            .catch(() => null)
        : Promise.resolve(undefined);
    const [g, n] = await Promise.all([ping(gateway), ping(INTERNET)]);
    if (gen !== generation) return; // inzwischen deaktiviert
    if (g !== undefined) {
      gwRow.push(g);
      lastGateway = g !== null;
    }
    if (n !== undefined) {
      netRow.push(n);
      lastInternet = n !== null;
    }
    renderStatus();
    window.setTimeout(() => {
      if (gen === generation) void tick(gen);
    }, INTERVAL_MS);
  }

  onStateChange(render);
  render();

  // --- Wer misst? Genau eine Ansicht, nur sichtbar ------------------------------------
  let netRunning = false;
  const runNet = (run: boolean) => {
    if (run === netRunning) return;
    netRunning = run;
    if (run) {
      const gen = ++generation;
      render();
      gwRow.render();
      netRow.render();
      void tick(gen);
    } else generation++; // laufende Kette endet beim nächsten Schritt
  };
  const sync = () => {
    const p = compactPollers({ compactOn: on, kind, hidden: document.hidden });
    // Erst anhalten, dann starten – so überlappen Ping und Temperatur nie.
    if (!p.net) runNet(false);
    if (!p.temps) tempsView.run(false);
    if (p.net) runNet(true);
    if (p.temps) tempsView.run(true);
  };
  document.addEventListener("visibilitychange", sync);

  function setKind(k: CompactKind): void {
    const was = kind;
    kind = k;
    netFoot.set(k);
    tempsFoot.set(k);
    p.el.hidden = k !== "net";
    tempsView.el.hidden = k !== "temps";
    if (on && was !== k) {
      // Alte Ansicht hält an, bevor die neue misst
      runNet(false);
      tempsView.run(false);
      if (was === "temps") tempsView.leave();
      if (k === "temps") tempsView.enter();
      sync();
    }
  }
  setKind("net");

  return {
    el,
    activate: () => {
      if (on) return;
      on = true;
      if (kind === "temps") tempsView.enter();
      sync();
    },
    deactivate: () => {
      if (!on) return;
      on = false;
      sync();
      if (kind === "temps") tempsView.leave();
    },
    setKind,
    kind: () => kind,
  };
}

