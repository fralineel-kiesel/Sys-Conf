// Modul „Temps“ (Etappe 2): Temperaturen live – ausschliesslich lesend.
// Karten von oben nach unten: Prozessor · Grafik · Laufwerke · Weitere Sensoren (eingeklappt).
//
// Messen NUR, solange die Seite sichtbar ist:
// * activate()/deactivate() kommen von main.ts (Modulwechsel, Kompaktmodus).
// * Fenster minimiert/verdeckt → document.visibilitychange → anhalten, danach weiter.
// * Ein Backend-Befehl pro Runde (temps_read mit den fälligen Gruppen), Takt als
//   setTimeout-Kette mit Generationszähler – nie zwei Runden gleichzeitig.
// * Beim Verlassen gibt temps_release alle Handles frei (PDH, NVML, Grafikadapter).
// Rhythmus: CPU + Grafik jede Sekunde, Weitere Sensoren alle 2 s, Laufwerke alle 5 s
// (Konstanten in tempsutil.ts).
import { errorText } from "../api";
import type { Val } from "../infotypes";
import { fmtMhz, fmtNumber } from "../format";
import { diskKindLabel, ok } from "../infoutil";
import { registerReportSection } from "../reportregistry";
import { temperaturesSection } from "../tempsreport";
import { temps } from "../tempstore";
import {
  CPU_DRIVER_TEXT,
  CPU_GPU_INTERVAL_MS,
  dueGroups,
  pawnioCardRelevant,
  FAN_HINT,
  fmtTemp,
  sensorKey,
  warmestZone,
  ZONE_HINT,
  zoneLabel,
  type Group,
} from "../tempsutil";
import type { CpuBlock, DriveTemp, GpuBlock, TempsSnapshot, ZoneTemp } from "../temptypes";
import { backend } from "../api";
import { h, replaceChildren } from "../ui/dom";
import { icon } from "../ui/icons";
import { confirmDialog } from "../ui/modal";
import { status } from "../ui/statusbar";
import { badge, kvRow, pageHead, panel, progress, tbutton, texButton, unavailable } from "../ui/widgets";
import { adminTempNotice, installButton, onPawnioChange, pawnioCard, refreshPawnio } from "./pawnio";
import { sensorView, type SensorView } from "./temps/sensor";
import type { DiskKind } from "../infotypes";

export interface TempsModule {
  el: HTMLElement;
  activate(): void;
  deactivate(): void;
  /** F5: sofort neu messen */
  refresh(): void;
}

/** Erklärung zu „Mehr erfahren“ (ohne Treiber). */
export function explainCpuTemp(): Promise<boolean> {
  return confirmDialog({
    title: "Warum fehlt die CPU-Temperatur?",
    message:
      "Windows hat keine offizielle Schnittstelle für die Temperatur des Prozessors. Programme wie HWiNFO lesen sie direkt aus Registern der CPU – " +
      "das geht nur über einen Kernel-Treiber. Sys-Conf kann dafür die optionale, signierte Komponente PawnIO nutzen. " +
      "Ohne PawnIO zeigt Sys-Conf alles andere (Auslastung, Takt, Grafik, Laufwerke) und – falls vorhanden – die ACPI-Zonen des Herstellers.",
    confirmText: "OK",
    infoOnly: true,
  });
}

export function createTemps(): TempsModule {
  // --- Gerüst ---------------------------------------------------------------------
  let paused = false;
  const pauseBtn = texButton("Pause", "pause", { onclick: () => setPaused(!paused), title: "Anzeige anhalten (es wird dann auch nicht gemessen)" });
  const sub = h("span", {}, "Live – gemessen wird nur, solange diese Seite offen ist.");
  const head = pageHead("temp", "Temperaturen", [sub], [pauseBtn], "red");

  const cpuCard = panel("PROZESSOR", { cls: "temps-card" });
  const gpuCard = panel("GRAFIK", { cls: "temps-card" });
  const driveCard = panel("LAUFWERKE", { cls: "temps-card" });
  /** Karte „PawnIO“ – nur wenn sie etwas zu sagen hat (läuft gerade, Neustart, Fehler) */
  const driverCard = panel("CPU-TEMPERATUR: PAWNIO", { cls: "temps-card" });
  driverCard.el.hidden = true;
  const extraHost = h("div", { class: "stack extra-host" }, driverCard.el);
  pawnioCard(driverCard.body);
  let pawnioState = "";
  onPawnioChange((p) => {
    driverCard.el.hidden = !pawnioCardRelevant(p.state);
    // Nach Installation/Deinstallation sofort neu messen (Backend hat die Sitzung verworfen)
    if (pawnioState === "busy" && p.state !== "busy") kick();
    pawnioState = p.state;
  });

  // Weitere Sensoren: eingeklappt, mit Dreieck
  let zonesOpen = false;
  const disclosure = h("button", { class: "disclosure", type: "button", "aria-expanded": "false" }, icon("triangle"), "WEITERE SENSOREN");
  const zoneCard = panel(disclosure, { cls: "temps-card zones-card" });
  zoneCard.body.hidden = true;
  zoneCard.el.hidden = true; // bis klar ist, ob es Zonen gibt
  disclosure.addEventListener("click", () => {
    zonesOpen = !zonesOpen;
    disclosure.setAttribute("aria-expanded", String(zonesOpen));
    zoneCard.body.hidden = !zonesOpen;
    if (zonesOpen) kick();
  });

  const el = h("section", { class: "view temps page-narrow", "data-view": "temps" }, head, h("div", { class: "stack" }, cpuCard.el, gpuCard.el, driveCard.el, extraHost, zoneCard.el));

  // --- Zeilen (bleiben erhalten, solange sich die Liste nicht ändert) -----------------
  const rows = new Map<string, SensorView>();
  const row = (key: string, label: string, sub?: string, neutral = false) => {
    let r = rows.get(key);
    if (!r) rows.set(key, (r = sensorView(label, temps.history(key), sub, neutral)));
    return r;
  };
  /** Kartenaufbau nur neu, wenn sich die Sensoren ändern (sonst nur Werte setzen). */
  const shapes = new Map<HTMLElement, string>();
  const reshape = (card: HTMLElement, shape: string, build: () => void) => {
    if (shapes.get(card) === shape) return;
    shapes.set(card, shape);
    build();
  };

  // --- Prozessor ------------------------------------------------------------------
  const cpuName = h("div", { class: "sub-head" });
  const loadBar = h("span", { class: "meter" });
  const clockText = h("span", { title: "Wie im Task-Manager: Basistakt × Prozessorleistung. Schwankt sehr schnell." });
  const cpuTempHost = h("div", {});
  let lastZones: ZoneTemp[] = [];
  const renderCpu = (c: CpuBlock, now: number) => {
    reshape(cpuCard.body, "cpu", () => replaceChildren(cpuCard.body, cpuName, kvRow("Auslastung", loadBar), kvRow("Takt (ca.)", clockText), cpuTempHost));
    cpuName.textContent = ok(c.name) ?? "Prozessor";
    const load = ok(c.load);
    if (load !== undefined) {
      replaceChildren(loadBar, progress(load / 100, { label: "CPU-Auslastung" }), h("span", { class: "meter-text" }, `${fmtNumber(load)} %`));
    } else replaceChildren(loadBar, unavailableWhy(c.load));
    const clock = ok(c.clockMhz);
    replaceChildren(clockText, clock !== undefined ? fmtMhz(clock) : unavailableWhy(c.clockMhz));

    if (c.temp.s === "ok") {
      const r = row(sensorKey.cpu(), c.tempLabel ?? "CPU-Temperatur", c.tempNote ?? undefined);
      reshape(cpuTempHost, "temp", () => replaceChildren(cpuTempHost, r.el));
      r.update(c.temp, now);
    } else if (c.needsDriver) {
      reshape(cpuTempHost, `driver:${lastZones.length}`, () => replaceChildren(cpuTempHost, driverArea()));
      updateApprox();
    } else if (c.temp.s === "admin") {
      // PawnIO bereit, nur die Adminrechte fehlen: deutliche Hinweisfläche statt leerer Messzeile
      reshape(cpuTempHost, "temp-admin", () => replaceChildren(cpuTempHost, adminTempNotice("temps")));
    } else {
      // Treiber da, aber kein Wert: konkreten Grund zeigen
      const r = row(sensorKey.cpu(), c.tempLabel ?? "CPU-Temperatur");
      const why = h("p", { class: "info-note" }, c.temp.s === "na" ? c.temp.why : "nicht verfügbar");
      reshape(cpuTempHost, `temp-na:${c.temp.s}`, () => replaceChildren(cpuTempHost, r.el, why));
      r.update(c.temp, now);
    }
  };
  const approx = h("span", {});
  const driverArea = () =>
    h(
      "div",
      { class: "driver-hint" },
      h("p", {}, CPU_DRIVER_TEXT),
      h("div", { class: "panel-actions" }, tbutton("Mehr erfahren", { onclick: () => void explainCpuTemp() }), installButton()),
      lastZones.length ? h("p", { class: "approx-line" }, approx) : null,
    );
  const updateApprox = () => {
    const z = warmestZone(lastZones);
    if (!z) return;
    replaceChildren(approx, "Ungefähre Systemtemperatur: ", h("strong", {}, fmtTemp(z.value)), h("span", { class: "dim" }, ` (${zoneLabel(z.name)} – nicht die CPU-Temperatur)`));
    approx.title = ZONE_HINT;
  };

  // --- Grafik -------------------------------------------------------------------------
  const gpuExtras = new Map<string, HTMLElement>();
  const renderGpus = (v: Val<GpuBlock[]>, now: number) => {
    if (v.s !== "ok") {
      reshape(gpuCard.body, "na", () => replaceChildren(gpuCard.body, unavailableWhy(v)));
      return;
    }
    const list = v.v;
    const shape = list.map((g, i) => `${i}:${g.name}:${g.temp.s}`).join("|");
    reshape(gpuCard.body, shape, () => {
      gpuExtras.clear();
      const parts: HTMLElement[] = [];
      list.forEach((g, i) => {
        const key = sensorKey.gpu(i, g.name);
        parts.push(
          h(
            "div",
            { class: "sub-head" },
            g.name,
            g.integrated ? badge("integriert") : null,
            g.basicDriver ? badge("Kein Hersteller-Treiber", "warn", "Microsoft-Basistreiber") : null,
          ),
        );
        if (g.temp.s === "ok") parts.push(row(key, "Temperatur").el);
        else parts.push(h("p", { class: "info-note" }, g.temp.s === "na" ? g.temp.why : "nicht verfügbar"));
        const extra = h("div", { class: "kv-split gpu-extra" });
        gpuExtras.set(key, extra);
        parts.push(extra);
      });
      replaceChildren(gpuCard.body, ...parts);
    });
    list.forEach((g, i) => {
      const key = sensorKey.gpu(i, g.name);
      if (g.temp.s === "ok") row(key, "Temperatur").update(g.temp, now);
      const extra = gpuExtras.get(key);
      if (!extra) return;
      const lines: HTMLElement[] = [];
      const val = (label: string, x: Val<number>, fmt: (n: number) => string, always: boolean) => {
        if (x.s === "ok") lines.push(kvRow(label, h("span", {}, fmt(x.v))));
        else if (always) lines.push(kvRow(label, unavailableWhy(x)));
      };
      const nvml = g.source === "nvml";
      if (g.fanPercent.s === "ok" || nvml) val("Lüfter", g.fanPercent, (n) => `${fmtNumber(n)} %`, nvml);
      else val("Lüfter", g.fanRpm, (n) => `${fmtNumber(n)} U/min`, false);
      val("Takt", g.clockMhz, fmtMhz, nvml);
      val("Auslastung", g.load, (n) => `${fmtNumber(n)} %`, nvml);
      val("Leistung", g.powerW, (n) => `${fmtNumber(n, 1)} W`, nvml);
      replaceChildren(extra, ...lines);
    });
  };

  // --- Laufwerke ----------------------------------------------------------------------
  const renderDrives = (v: Val<DriveTemp[]>, now: number) => {
    if (v.s !== "ok") {
      reshape(driveCard.body, "na", () => replaceChildren(driveCard.body, unavailableWhy(v)));
      return;
    }
    const shape = v.v.map((d) => `${d.index}:${d.temp.s}`).join("|") || "empty";
    reshape(driveCard.body, shape, () => {
      if (!v.v.length) return replaceChildren(driveCard.body, h("p", { class: "dim" }, "Keine Laufwerke gefunden."));
      replaceChildren(
        driveCard.body,
        ...v.v.flatMap((d) => {
          const r = row(sensorKey.drive(d.index), ok(d.model) ?? `Laufwerk ${d.index}`, `${diskKindLabel(d.kind as DiskKind)} · Nr. ${d.index}`);
          return d.temp.s === "ok" ? [r.el] : [r.el, h("p", { class: "info-note" }, d.temp.s === "na" ? d.temp.why : "nicht verfügbar")];
        }),
      );
    });
    for (const d of v.v) row(sensorKey.drive(d.index), ok(d.model) ?? `Laufwerk ${d.index}`).update(d.temp, now);
  };

  // --- Weitere Sensoren ---------------------------------------------------------------
  const renderZones = (v: Val<ZoneTemp[]>, now: number) => {
    lastZones = v.s === "ok" ? v.v : [];
    zoneCard.el.hidden = lastZones.length === 0;
    updateApprox();
    if (!lastZones.length) return;
    reshape(zoneCard.body, lastZones.map((z) => z.name).join("|"), () =>
      replaceChildren(
        zoneCard.body,
        ...lastZones.map((z) => row(sensorKey.zone(z.name), zoneLabel(z.name), undefined, true).el),
        h("p", { class: "info-note" }, ZONE_HINT),
        h("p", { class: "info-note" }, FAN_HINT),
      ),
    );
    // ACPI-Zonen haben keine Schwellen von Sys-Conf: neutral angezeigt (kein Grün/Rot)
    for (const z of lastZones) row(sensorKey.zone(z.name), zoneLabel(z.name), undefined, true).updateRaw(z.value, now);
  };

  // --- Messschleife -------------------------------------------------------------------
  let active = false;
  let gen = 0;
  let timer: number | undefined;
  let last: Partial<Record<Group, number>> = {};
  let needsDriver = true;

  /** Welche Gruppen messen? Zonen nur, wenn aufgeklappt oder als Ersatz für die CPU nötig. */
  const enabled = (): Group[] => {
    const g: Group[] = ["cpu", "gpu", "drives"];
    if (zonesOpen || needsDriver || last.zones === undefined) g.push("zones");
    return g;
  };

  const apply = (s: TempsSnapshot, now: number) => {
    temps.note(s);
    if (s.zones) renderZones(s.zones, now);
    if (s.cpu) {
      needsDriver = s.cpu.needsDriver;
      renderCpu(s.cpu, now);
    }
    if (s.gpus) renderGpus(s.gpus, now);
    if (s.drives) renderDrives(s.drives, now);
  };

  const round = async (my: number) => {
    if (my !== gen) return;
    const started = Date.now();
    const due = dueGroups(started, last, enabled());
    if (due.length) {
      try {
        const snap = await backend.tempsRead({
          cpu: due.includes("cpu"),
          gpu: due.includes("gpu"),
          drives: due.includes("drives"),
          zones: due.includes("zones"),
          keep: true,
        });
        if (my !== gen) return; // inzwischen angehalten
        for (const g of due) last[g] = started;
        apply(snap, Date.now());
      } catch (e) {
        if (my !== gen) return;
        status(errorText(e), "error");
      }
    }
    // Nächste Runde im Sekundentakt (die Dauer der Abfrage zählt mit)
    const wait = Math.max(100, CPU_GPU_INTERVAL_MS - (Date.now() - started));
    timer = window.setTimeout(() => void round(my), wait);
  };

  const running = () => active && !paused && !document.hidden;
  let wasRunning = false;
  /** Starten bzw. anhalten je nach Zustand (sichtbar, nicht pausiert). */
  const sync = () => {
    const run = running();
    if (run === wasRunning) return;
    wasRunning = run;
    gen++;
    window.clearTimeout(timer);
    if (run) {
      last = {};
      void round(gen);
    } else {
      // Lücke im Verlauf markieren und alles freigeben
      const now = Date.now();
      for (const r of rows.values()) r.redraw(now);
      void backend.tempsRelease().catch(() => {});
    }
  };
  /** Sofort eine Runde (z. B. Zonen aufgeklappt, F5). */
  const kick = () => {
    if (!running()) return;
    gen++;
    window.clearTimeout(timer);
    last = {};
    void round(gen);
  };

  function setPaused(p: boolean): void {
    paused = p;
    pauseBtn.replaceChildren(icon(p ? "play" : "pause"), p ? "Fortsetzen" : "Pause");
    pauseBtn.title = p ? "Messen und Anzeige fortsetzen" : "Anzeige anhalten (es wird dann auch nicht gemessen)";
    sub.textContent = p ? "Angehalten – die Werte bleiben stehen." : "Live – gemessen wird nur, solange diese Seite offen ist.";
    if (!p) markGap();
    sync();
  }
  /** Nach einer Pause/Unterbrechung: Linie nicht über die Lücke ziehen. */
  const markGap = () => {
    const now = Date.now();
    for (const key of rows.keys()) temps.history(key).add(now, null);
  };

  // Fenster minimiert oder verdeckt → anhalten (WebView2 meldet das als „hidden“)
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden && active) markGap();
    sync();
  });

  // Berichtsabschnitt: Einzelmessung beim Erzeugen + Min/Max, falls die Seite offen war
  registerReportSection({
    id: "temps",
    title: "Temperaturen",
    order: 35,
    defaultOn: true,
    build: async () => temperaturesSection(await temps.measureOnce(), temps.stats(), temps.session()),
  });

  return {
    el,
    activate() {
      if (active) return;
      active = true;
      temps.begin();
      void refreshPawnio();
      rows.clear();
      shapes.clear();
      sync();
    },
    deactivate() {
      if (!active) return;
      active = false;
      temps.end();
      sync();
    },
    refresh: () => kick(),
  };
}

/** „nicht verfügbar“ mit Grund im Tooltip (auch für Admin-Fälle). */
function unavailableWhy<T>(v: Val<T>): HTMLElement {
  return unavailable(v.s === "na" ? v.why : v.s === "admin" ? "nur mit Adminrechten" : undefined);
}
