// Modul „Übersicht“: Dashboard wie in docs/design/uebersicht-mockup.html.
// Kopf: Hostname, Windows-Version, Admin-Status, darunter Modell und Seriennummer.
// Karten im Raster: System, Temperaturen (eine Messung beim Öffnen), Netzwerk, Speicher, Akku (nur mit
// Akku), Letzte Checks (gespeichertes Ergebnis dieses Geräts, startet nie eine Prüfung).
//
// Die Übersicht öffnet sofort; jede Karte füllt sich einzeln, sobald ihre Daten da sind
// (gemeinsamer Zwischenspeicher infostore.ts – dieselben Daten wie im Modul Infos).
// Der Gesundheitsstatus der Laufwerke braucht PowerShell und wird hier darum nur auf
// Klick geprüft (oder angezeigt, wenn der Reiter Laufwerke ihn schon geholt hat).
import { fmtBytes, fmtNumber, fmtUptime, fmtWh } from "../format";
import { info, type InfoKind } from "../infostore";
import { activationLabel, batteryRating, deviceName, healthLabel, memoryTypeOf, ok, slotsText, usageKind, usagePercent, valText, windowsLabel } from "../infoutil";
import type { Volume } from "../infotypes";
import { nav } from "../nav";
import { ipv4Dns, ipv4Gateway, maskToPrefix } from "../netutil";
import { onStateChange, primaryAdapter, state, wifiFor } from "../state";
import { askRestartAsAdmin } from "../ui/admin";
import { h, replaceChildren } from "../ui/dom";
import { icon } from "../ui/icons";
import { adminBadge, copyable, kvRow, linkButton, notSetBadge, pageHead, panel, progress, statusDot, statusText, tbutton, unavailable, valView } from "../ui/widgets";
import { errorText } from "../api";
import { temps } from "../tempstore";
import { checks } from "../checkstore";
import { perf } from "../perfstore";
import { currentModeText, powerSummary, startupSummary } from "../perfutil";
import { fmtRunTime, overallStatus, STATUS_LABEL, statusKind, summarize, summaryText, topFindings } from "../checksutil";
import { CPU_ADMIN_SHORT, CPU_ADMIN_TEXT, CPU_DRIVER_TEXT, fmtTemp, levelKind, levelLabel } from "../tempsutil";
import type { TempReading, TempsSnapshot } from "../temptypes";
import { usageOf, volumeUsedText } from "./infos/drives";

export { windowsLabel } from "../infoutil";

/** Höchstens so viele weitere Laufwerke in der Speicher-Karte */
const MAX_OTHER_VOLUMES = 3;

/** Kartenzeile „lädt …“ bzw. Fehler, solange die Daten fehlen. */
function pending(kind: InfoKind): HTMLElement {
  const err = info.error(kind);
  return err ? h("span", { class: "dim", title: err }, "nicht verfügbar") : h("span", { class: "dim" }, "lädt …");
}

export interface OverviewView {
  el: HTMLElement;
  activate(): void;
  deactivate(): void;
  /** „Aktualisieren“ (F5): Daten der Karten neu lesen */
  refresh(): void;
}

/** `onReport`: Bericht-Dialog öffnen (fehlt er, ist der Button gesperrt). */
export function createOverview(onReport?: () => void): OverviewView {
  const host = h("span", {}, "…");
  const sub = h("div", { class: "page-sub" });
  const deviceLine = h("div", { class: "page-sub" });
  const reportBtn = tbutton("Bericht exportieren …", { onclick: onReport, title: "Bericht über dieses Gerät als HTML oder Text" });
  reportBtn.disabled = !onReport;
  const head = pageHead("laptop", host, [sub], [reportBtn]);
  // pageHead legt selbst ein .page-sub an – unseres ersetzt es (wird bei jeder Änderung neu befüllt)
  head.querySelector(".page-sub")?.replaceWith(sub, deviceLine);
  const headIcon = head.querySelector(".page-icon") as HTMLElement;

  const details = (tab: "system" | "hardware" | "drives" | "battery") => linkButton("Details →", () => nav.showInfo(tab), "Im Modul Infos öffnen");

  // --- Karten -------------------------------------------------------------------------
  const systemCard = panel("SYSTEM", { cls: "kv-split" });
  const storageCard = panel("SPEICHER", { cls: "kv-split" });
  const batteryCard = panel("AKKU", { cls: "kv-split" });
  const netCard = panel("NETZWERK", { cls: "kv-split" });
  const healthLink = linkButton("Netz-Health prüfen →", () => nav.startHealth(), "Health-Check im Modul Netz starten");
  const openNet = linkButton("Netz öffnen", () => nav.show("adapters"));

  const tempCard = panel("TEMPERATUREN", { cls: "kv-split" });
  const checksCard = panel("LETZTE CHECKS", { cls: "chk-ov" });
  const perfCard = panel("LEISTUNG", { cls: "kv-split" });
  const grid = h(
    "div",
    { class: "dash-grid" },
    systemCard.el,
    tempCard.el,
    netCard.el,
    storageCard.el,
    batteryCard.el,
    checksCard.el,
    perfCard.el,
  );
  // Ohne Akku entfällt die Karte – das Raster ordnet sich neu
  batteryCard.el.hidden = true;

  const view = h("section", { class: "view overview", "data-view": "overview" }, head, grid);

  // --- Kopf -------------------------------------------------------------------------------
  const renderHead = () => {
    host.textContent = state.hostname || "…";
    host.title = "Computername";
    replaceChildren(
      sub,
      h("span", {}, windowsLabel(state.windows)),
      state.windows && !state.windows.supported ? h("span", { class: "tag-warn" }, "(nicht offiziell unterstützt)") : null,
      h("span", { class: "dim" }, "·"),
      state.isAdmin
        ? adminBadge()
        : h(
            "span",
            { class: "status" },
            "Ohne Adminrechte",
            linkButton("Als Admin neu starten", () => void askRestartAsAdmin(), "Sys-Conf mit Administratorrechten neu starten"),
          ),
    );
    const sys = info.get("system");
    if (!sys) {
      replaceChildren(deviceLine, h("span", { class: "dim" }, info.error("system") ? "Gerät: nicht verfügbar" : "Gerät wird ermittelt …"));
      return;
    }
    const d = sys.device;
    headIcon.replaceChildren(icon(d.portable ? "laptop" : "desktop", "dark"));
    const model = deviceName(ok(d.manufacturer), ok(d.model));
    replaceChildren(
      deviceLine,
      model ? copyable(model) : notSetBadge(d.model.s === "empty" ? d.model.raw : ""),
      h("span", { class: "dim" }, "·"),
      h("span", {}, "Seriennr."),
      valView(d.serial),
    );
  };

  // --- System -------------------------------------------------------------------------------
  const renderSystem = () => {
    const hw = info.get("hardware");
    const sys = info.get("system");
    replaceChildren(systemCard.right, details("system"));
    const rows: HTMLElement[] = [];
    if (hw) {
      const c = hw.cpu;
      rows.push(kvRow("Prozessor", c.shortName ? h("span", { title: valText(c.name) }, c.shortName) : valView(c.name, { copy: false })));
      const mods = ok(hw.memory.modules);
      const kind = memoryTypeOf(mods);
      const installed = ok(hw.memory.installed);
      const used = ok(hw.memory.used);
      const usable = ok(hw.memory.usable);
      const ram = installed ? `${fmtBytes(installed)}${kind ? ` ${kind}` : ""}` : valText(hw.memory.installed);
      const usedText = used !== undefined && usable ? ` · ${fmtNumber((used / usable) * 100)} % belegt` : "";
      rows.push(kvRow("Arbeitsspeicher", h("span", {}, ram, h("span", { class: "dim" }, usedText))));
      rows.push(kvRow("RAM-Slots", h("span", {}, slotsText(mods) ?? valText(hw.memory.modules))));
    } else {
      rows.push(kvRow("Prozessor", pending("hardware")), kvRow("Arbeitsspeicher", pending("hardware")));
    }
    if (sys) {
      const w = sys.windows;
      const up = h("span", {}, valText(w.uptimeSec, fmtUptime));
      if (w.fastStartup) up.title = "Schnellstart ist an: Herunterfahren zählt nicht als Neustart.";
      rows.push(kvRow("Laufzeit", up));
      const act = w.activation.s === "ok" ? activationLabel(w.activation.v) : null;
      rows.push(kvRow("Aktivierung", act ? statusText(act.kind, act.text) : valView(w.activation)));
    } else {
      rows.push(kvRow("Laufzeit", pending("system")), kvRow("Aktivierung", pending("system")));
    }
    replaceChildren(systemCard.body, ...rows);
  };

  // --- Speicher -------------------------------------------------------------------------------
  const smallBar = (v: Volume) => {
    const u = usageOf(v);
    if (u === null) return null;
    const k = usageKind(u);
    return progress(u, { kind: k === "ok" ? undefined : k, label: `Belegung ${v.letter}` });
  };
  const renderStorage = () => {
    replaceChildren(storageCard.right, details("drives"));
    const st = info.get("storage");
    if (!st) return replaceChildren(storageCard.body, kvRow("Systemlaufwerk", pending("storage")));
    const vols = ok(st.volumes) ?? [];
    const sys = vols.find((v) => v.system) ?? vols[0];
    const rows: HTMLElement[] = [];
    if (sys) {
      const u = usageOf(sys);
      rows.push(kvRow(`${sys.letter} (System)`, h("span", { class: u !== null && usageKind(u) !== "ok" ? `tag-${usageKind(u)}` : "" }, volumeUsedText(sys))));
      const bar = smallBar(sys);
      if (bar) rows.push(bar);
      // Gesundheit: nur anzeigen, wenn bekannt – sonst auf Klick prüfen (PowerShell, nie automatisch)
      const health = info.get("health");
      let healthEl: HTMLElement;
      if (health) {
        const l = healthLabel(health.find((x) => x.index === sys.diskIndex)?.health);
        healthEl = statusText(l.kind, l.text);
      } else if (info.loading("health")) {
        healthEl = h("span", { class: "dim" }, "wird geprüft …");
      } else {
        healthEl = linkButton(info.error("health") ? "erneut prüfen" : "prüfen", () => void info.load("health").catch(() => {}), "Gesundheitsstatus laut Windows abfragen (dauert einige Sekunden)");
      }
      rows.push(kvRow("Gesundheit", healthEl));
    } else {
      rows.push(kvRow("Systemlaufwerk", valView(st.volumes)));
    }
    const others = vols.filter((v) => v !== sys && v.kind !== "network" && v.kind !== "cdrom" && usageOf(v) !== null).slice(0, MAX_OTHER_VOLUMES);
    for (const v of others) {
      const label = ok(v.label);
      const u = usageOf(v)!;
      rows.push(
        kvRow(
          label ? `${v.letter} ${label}` : v.letter,
          h("span", { class: usageKind(u) !== "ok" ? `tag-${usageKind(u)}` : "" }, `${volumeUsedText(v)} (${usagePercent(u)} %)`),
        ),
      );
    }
    replaceChildren(storageCard.body, ...rows);
  };

  // --- Akku -------------------------------------------------------------------------------------
  const renderBattery = () => {
    const present = info.get("batteryPresent");
    batteryCard.el.hidden = present !== true;
    if (!present) return;
    replaceChildren(batteryCard.right, details("battery"));
    const bi = info.get("battery");
    const b = bi && ok(bi.batteries)?.[0];
    if (!bi || !b) return replaceChildren(batteryCard.body, kvRow("Zustand", bi ? valView(bi.batteries) : pending("battery")));
    const hl = ok(b.health);
    const rows: HTMLElement[] = [];
    if (hl) {
      const r = batteryRating(hl.percent);
      rows.push(kvRow("Zustand", h("span", { class: "big-value", title: `${r.label}: ${r.sentence}` }, `${fmtNumber(hl.percent)} %`)));
      rows.push(progress(hl.percent / 100, { kind: r.kind === "ok" ? undefined : r.kind, label: "Akkuzustand" }));
      rows.push(kvRow("Einordnung", statusText(r.kind, r.label)));
    } else {
      rows.push(kvRow("Zustand", valView(b.health)));
    }
    const full = ok(b.fullMwh);
    const design = ok(b.designMwh);
    rows.push(kvRow("Kapazität", h("span", {}, full && design ? `${fmtNumber(full / 1000, 1)} von ${fmtWh(design)}` : valText(b.fullMwh, fmtWh))));
    rows.push(kvRow("Ladezyklen", h("span", { class: b.cycles.s === "ok" ? "" : "dim" }, b.cycles.s === "ok" ? fmtNumber(b.cycles.v) : "nicht gemeldet")));
    replaceChildren(batteryCard.body, ...rows);
  };

  // --- Temperaturen (Etappe 2): EINE Messung beim Öffnen, kein Polling ---------------------------
  let tempsPending = false;
  const tempValue = (r: TempReading, title?: string) => {
    const el = statusText(levelKind(r.level), `${fmtTemp(r.value)} · ${levelLabel(r.level)}`);
    el.title = title ?? "";
    return el;
  };
  const renderTemps = (snap: TempsSnapshot | null, err?: string) => {
    replaceChildren(tempCard.right, linkButton("Details →", () => nav.show("temps"), "Im Modul Temps öffnen (live)"));
    if (!snap) {
      const p = h("span", { class: "dim", title: err ?? "" }, err ? "nicht verfügbar" : "lädt …");
      return replaceChildren(tempCard.body, kvRow("CPU", p));
    }
    const rows: HTMLElement[] = [];
    const c = snap.cpu;
    if (c?.temp.s === "ok") rows.push(kvRow("CPU", tempValue(c.temp.v, c.tempLabel ?? undefined)));
    else if (c?.needsDriver) rows.push(kvRow("CPU", linkButton("Treiber nötig", () => nav.show("temps"), CPU_DRIVER_TEXT)));
    else if (c?.temp.s === "admin") rows.push(kvRow("CPU", linkButton(CPU_ADMIN_SHORT, () => nav.show("temps"), CPU_ADMIN_TEXT)));
    else rows.push(kvRow("CPU", unavailable(c && c.temp.s === "na" ? c.temp.why : undefined)));
    const gpus = ok(snap.gpus) ?? [];
    const g = gpus.find((x) => x.temp.s === "ok");
    if (g && g.temp.s === "ok") rows.push(kvRow("Grafik", tempValue(g.temp.v, g.name)));
    // Integrierte Grafik hat keinen eigenen Sensor – das ist kein Fehler (neutral, ohne Ampel)
    else if (gpus[0]?.integrated) rows.push(kvRow("Grafik", h("span", { class: "dim", title: gpus[0].name }, "teilt Sensor mit CPU")));
    else if (gpus[0]) rows.push(kvRow("Grafik", unavailable(gpus[0].temp.s === "na" ? gpus[0].temp.why : undefined)));
    const drives = (ok(snap.drives) ?? []).flatMap((d) => (d.temp.s === "ok" ? [{ d, t: d.temp.v }] : []));
    const warmest = drives.reduce<(typeof drives)[number] | null>((a, x) => (!a || x.t.value > a.t.value ? x : a), null);
    if (warmest) rows.push(kvRow(drives.length > 1 ? "Laufwerk (wärmstes)" : "Laufwerk", tempValue(warmest.t, ok(warmest.d.model))));
    else rows.push(kvRow("Laufwerk", unavailable("Kein Laufwerk meldet eine Temperatur.")));
    replaceChildren(tempCard.body, ...rows);
  };
  const loadTemps = () => {
    if (tempsPending) return;
    tempsPending = true;
    // nicht blockierend: die Karte zeigt „lädt …“, bis die Messung zurück ist
    temps
      .measureOnce()
      .then((s) => renderTemps(s))
      .catch((e) => renderTemps(null, errorText(e)))
      .finally(() => (tempsPending = false));
  };
  renderTemps(temps.last());

  // --- Netzwerk (Etappe 0) ---------------------------------------------------------------------
  const renderNet = () => {
    const a = primaryAdapter();
    replaceChildren(
      netCard.right,
      state.loading && !state.adapters.length ? statusText("off", "lädt …") : a ? statusText("ok", "Verbunden") : statusText("err", "Kein Netz"),
    );
    const dash = () => h("span", { class: "dim" }, "–");
    if (!a) {
      replaceChildren(
        netCard.body,
        kvRow("Adapter", h("span", { class: "dim" }, state.loading ? "lädt …" : "keiner mit Standardgateway")),
        kvRow("IPv4", dash()),
        kvRow("Gateway", dash()),
        kvRow("DNS", dash()),
        h("div", { class: "card-foot row-actions" }, healthLink, openNet),
      );
      return;
    }
    const wifi = wifiFor(a);
    const v4 = a.ipv4[0];
    const prefix = v4 ? maskToPrefix(v4.subnetMask) : null;
    const gw = ipv4Gateway(a) ?? a.gateways[0];
    const dns = ipv4Dns(a);
    const adapterText = wifi?.connected && wifi.ssid ? `${a.name} · ${wifi.ssid}` : a.name;
    replaceChildren(
      netCard.body,
      kvRow("Adapter", h("span", { title: a.description }, adapterText)),
      kvRow("IPv4", v4 ? h("span", {}, copyable(v4.address), prefix !== null ? h("span", { class: "dim" }, ` /${prefix}`) : null) : dash()),
      kvRow("Gateway", gw ? copyable(gw) : dash()),
      kvRow("DNS", dns.length ? copyable(dns[0]) : a.dnsServers[0] ? copyable(a.dnsServers[0]) : dash()),
      h("div", { class: "card-foot row-actions" }, healthLink, openNet),
    );
  };

  // --- Letzte Checks (nur das gespeicherte Ergebnis dieses Geräts – startet nie eine Prüfung) ---
  const renderChecks = () => {
    replaceChildren(checksCard.right, linkButton("Details →", () => nav.show("checks"), "Im Modul Checks öffnen"));
    const r = checks.last();
    if (!r) return replaceChildren(checksCard.body, h("span", { class: "dim" }, "lädt …"));
    const lines: (HTMLElement | null)[] = [];
    if (!r.checks) {
      lines.push(h("div", {}, "Noch nicht geprüft."), h("div", {}, linkButton("Zu den Checks →", () => nav.show("checks"), "„Prüfung starten“ im Modul Checks")));
    } else {
      const win11 = state.windows?.isWin11 ?? true;
      const s = summarize(r.checks.findings, win11);
      lines.push(h("div", { class: "dim small" }, `Geprüft am ${fmtRunTime(r.checks.at)}`));
      lines.push(h("div", { class: "chk-ov-sum" }, statusDot(statusKind(overallStatus(s))), h("span", {}, summaryText(s))));
      const top = topFindings(r.checks.findings, win11);
      if (top.length)
        lines.push(
          h(
            "ul",
            { class: "chk-ov-top" },
            ...top.map((f) => h("li", { title: `${f.value} – ${f.explain}` }, statusText(statusKind(f.status), STATUS_LABEL[f.status]), h("span", { class: "chk-ov-name" }, f.title))),
          ),
        );
    }
    if (r.cooling) lines.push(h("div", { class: "chk-ov-cool" }, h("span", { class: "dim" }, "Kühlung"), statusText(statusKind(r.cooling.status), r.cooling.verdict)));
    replaceChildren(checksCard.body, ...lines);
  };
  checks.onChange(renderChecks);
  renderChecks();

  // --- Leistung (nur lesen: Modus, Energie, Autostart, letzte Änderung) ----------------------
  const renderPerf = () => {
    replaceChildren(perfCard.right, linkButton("Details →", () => nav.show("power"), "Im Modul Leistung öffnen"));
    const st = perf.state();
    if (!st) return replaceChildren(perfCard.body, h("span", { class: "dim" }, perf.error() ? "nicht verfügbar" : "lädt …"));
    const last = st.history.entries[0];
    replaceChildren(
      perfCard.body,
      kvRow("Modus", currentModeText(st)),
      kvRow("Energie", powerSummary(st)),
      kvRow("Autostart", startupSummary(st.startup)),
      kvRow("Zuletzt", last ? h("span", { title: `Letzte Änderung durch Sys-Conf: ${last.label}` }, last.label) : h("span", { class: "dim" }, "keine Änderung")),
    );
  };
  perf.onChange(renderPerf);
  renderPerf();

  onStateChange(() => {
    renderHead();
    renderNet();
    renderChecks();
  });
  // Jede Karte zeichnet sich neu, sobald ihre Daten ankommen (einzeln, nicht alle auf einmal)
  info.onChange((k) => {
    if (k === "system") {
      renderHead();
      renderSystem();
    } else if (k === "hardware") renderSystem();
    else if (k === "storage" || k === "health") renderStorage();
    else if (k === "battery" || k === "batteryPresent") renderBattery();
  });
  renderHead();
  renderNet();
  renderSystem();
  renderStorage();
  renderBattery();

  /** Daten der Karten laden (oder aus dem Speicher). force = neu lesen. */
  const load = (force: boolean) => {
    const quiet = () => {};
    info.load("system", force).catch(quiet);
    info.load("hardware", force).catch(quiet);
    info.load("storage", force).catch(quiet);
    info
      .load("batteryPresent", force)
      .then((has) => (has ? info.load("battery", force) : undefined))
      .catch(quiet);
    // Gesundheit (PowerShell) nur neu holen, wenn sie schon einmal geholt wurde
    if (force && info.get("health")) info.load("health", true).catch(quiet);
    loadTemps();
    void checks.load();
    void perf.load(force);
  };

  return {
    el: view,
    // Erst wenn die Übersicht sichtbar wird – und im nächsten Frame, damit das Fenster zuerst steht
    activate: () => requestAnimationFrame(() => load(false)),
    deactivate: () => {},
    refresh: () => load(true),
  };
}
