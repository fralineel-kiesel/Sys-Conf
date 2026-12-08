// Modul „Übersicht“: Dashboard nach docs/design/uebersicht-mockup.html (Etappe 6 neu angeordnet).
// Kopf: Gerätename, EINE Unterzeile „Modell · Windows-Ausgabe und -Version · Seriennr. …“.
// Sieben Karten: System, Temperaturen, Netzwerk, Speicher, Akku (nur mit Akku), Letzte Checks, Leistung.
//
// Raster (Regeln in overviewutil.ts, getestet): ab 1120 px Inhaltsbreite vier Spalten in zwei Zeilen,
// darunter drei Spalten mit einer flachen Leistungskarte über die ganze Breite. Karten werden nicht
// auf die Fensterhöhe gestreckt: Zeilen sind 200–260 px hoch (Variablen in :root), Rest bleibt frei.
//
// Die Übersicht öffnet sofort; jede Karte füllt sich einzeln, sobald ihre Daten da sind
// (gemeinsamer Zwischenspeicher infostore.ts – dieselben Daten wie im Modul Infos).
// Beim Öffnen werden einmal (nicht blockierend, kein Polling) gelesen: Temperaturen (Einzelmessung) und
// die SMART-Werte des Systemlaufwerks (IOCTL, kein PowerShell – siehe infos/smart.ts).
import { fmtBytes, fmtDateTime, fmtNumber, fmtUptime, fmtWh } from "../format";
import { info } from "../infostore";
import { activationLabel, batteryRating, deviceName, memoryTypeOf, MEMORY_SOLDERED_TEXT, ok, slotsText, usageKind, valText } from "../infoutil";
import type { Val } from "../infotypes";
import { nav } from "../nav";
import { ipv4Dns, ipv4Gateway, maskToPrefix } from "../netutil";
import { onStateChange, primaryAdapter, state, wifiFor } from "../state";
import { h, replaceChildren } from "../ui/dom";
import { icon } from "../ui/icons";
import { copyable, kvLine, linkButton, notSetBadge, pageHead, panel, progress, statusDot, statusText, tbutton, unavailable } from "../ui/widgets";
import { errorText } from "../api";
import { temps } from "../tempstore";
import { checks } from "../checkstore";
import { perf } from "../perfstore";
import { currentModeText, powerSummary, startupSummary } from "../perfutil";
import { CPU_ADMIN_TEXT, CPU_DRIVER_TEXT, fmtTemp } from "../tempsutil";
import type { SmartDetails, TempReading, TempsSnapshot } from "../temptypes";
import {
  checkLines,
  checksWhen,
  dashAreas,
  dashColumns,
  fmtClockTime,
  perfIsFlat,
  smartStatus,
  tempBar,
  tempWord,
  windowsBuild,
  windowsShort,
  writtenText,
} from "../overviewutil";
import { loadSmart } from "./infos/smart";
import { usageOf, volumeUsedText } from "./infos/drives";

export { windowsLabel } from "../infoutil";

/** „lädt …“ bzw. „nicht verfügbar“ (Grund im Tooltip), solange die Daten fehlen. */
function pending(err: string | undefined): HTMLElement {
  return err ? unavailable(err) : h("span", { class: "dim" }, "lädt …");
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
  // --- Kopf ---------------------------------------------------------------------------------
  const host = h("span", {}, "…");
  const sub = h("div", { class: "page-sub dash-sub" });
  const reportBtn = tbutton("Bericht exportieren …", { onclick: onReport, title: "Bericht über dieses Gerät als HTML oder Text" });
  reportBtn.disabled = !onReport;
  const head = pageHead("laptop", host, [], [reportBtn]);
  head.querySelector(".page-sub")?.replaceWith(sub);
  const headIcon = head.querySelector(".page-icon") as HTMLElement;

  // --- Karten (Titel = Link ins Modul) -----------------------------------------------------------
  const card = (title: string, cls: string, link: () => void, linkTitle: string) => panel(title, { cls: `dash-card ${cls}`, link, linkTitle });
  const systemCard = card("SYSTEM", "dash-system", () => nav.showInfo("system"), "Im Modul Infos öffnen");
  const tempCard = card("TEMPERATUREN", "dash-temps", () => nav.show("temps"), "Im Modul Temps öffnen (live)");
  const netCard = card("NETZWERK", "dash-net", () => nav.show("adapters"), "Im Modul Netz öffnen");
  const storageCard = card("SPEICHER", "dash-storage", () => nav.showInfo("drives"), "Laufwerke im Modul Infos öffnen");
  const batteryCard = card("AKKU", "dash-battery", () => nav.showInfo("battery"), "Akku im Modul Infos öffnen");
  const checksCard = card("LETZTE CHECKS", "dash-checks", () => nav.show("checks"), "Im Modul Checks öffnen");
  const perfCard = card("LEISTUNG", "dash-perf", () => nav.show("power"), "Im Modul Leistung öffnen");
  const cards = { system: systemCard, temps: tempCard, net: netCard, storage: storageCard, battery: batteryCard, checks: checksCard, perf: perfCard };
  for (const [area, c] of Object.entries(cards)) c.el.style.gridArea = area; // CSSOM – mit der CSP erlaubt

  const grid = h("div", { class: "dash-grid" }, ...Object.values(cards).map((c) => c.el));
  // Ohne Akku entfällt die Karte – das Raster ordnet sich neu (dashAreas)
  batteryCard.el.hidden = true;

  const view = h("section", { class: "view overview", "data-view": "overview" }, head, grid);

  // --- Raster: Spalten nach der Breite des Inhalts (nicht des Fensters) -------------------------
  let cols: 3 | 4 = 3;
  const layout = () => {
    const width = grid.clientWidth;
    if (!width) return;
    const fs = parseFloat(getComputedStyle(document.documentElement).fontSize) || 12;
    cols = dashColumns(width, fs);
    const areas = dashAreas(cols, !batteryCard.el.hidden);
    grid.style.gridTemplateColumns = `repeat(${cols}, minmax(0, 1fr))`;
    grid.style.gridTemplateAreas = areas.map((r) => `"${r}"`).join(" ");
    grid.style.gridTemplateRows = perfIsFlat(cols) ? "var(--dash-row) var(--dash-row) auto" : "var(--dash-row) var(--dash-row)";
    grid.dataset.cols = String(cols);
  };
  new ResizeObserver(() => layout()).observe(grid);

  // --- Kopf ---------------------------------------------------------------------------------------
  const renderHead = () => {
    host.textContent = state.hostname || "…";
    host.title = "Computername";
    const sys = info.get("system");
    const parts: (HTMLElement | null)[] = [];
    if (sys) {
      const d = sys.device;
      headIcon.replaceChildren(icon(d.portable ? "laptop" : "desktop", "dark"));
      const model = deviceName(ok(d.manufacturer), ok(d.model));
      parts.push(model ? h("span", { class: "dash-model", title: model }, model) : notSetBadge(d.model.s === "empty" ? d.model.raw : ""));
    } else {
      parts.push(h("span", { class: "dim", title: info.error("system") ?? "" }, info.error("system") ? "Gerät: nicht verfügbar" : "Gerät wird ermittelt …"));
    }
    const win = h("span", { title: windowsBuild(state.windows) }, windowsShort(state.windows));
    parts.push(dot(), win);
    if (state.windows && !state.windows.supported) parts.push(h("span", { class: "tag-warn" }, "(nicht offiziell unterstützt)"));
    if (sys) {
      const s = sys.device.serial;
      // Seriennummer bleibt markierbar (Text, kein Button) – Klick kopiert nicht, Markieren + Strg+C geht
      const serial = s.s === "ok" ? h("span", { class: "selectable" }, s.v) : s.s === "empty" ? notSetBadge(s.raw) : unavailable(s.s === "na" ? s.why : undefined);
      parts.push(dot(), h("span", { class: "nowrap" }, "Seriennr. ", serial));
    }
    replaceChildren(sub, ...parts);
  };
  const dot = () => h("span", { class: "dash-sep", "aria-hidden": "true" }, "·");

  // --- System -------------------------------------------------------------------------------------
  const renderSystem = () => {
    const hw = info.get("hardware");
    const sys = info.get("system");
    const rows: HTMLElement[] = [];
    if (hw) {
      const c = hw.cpu;
      rows.push(kvLine("Prozessor", c.shortName ?? valText(c.name), { title: valText(c.name) }));
      const mods = ok(hw.memory.modules);
      const kind = memoryTypeOf(mods);
      const installed = ok(hw.memory.installed);
      const used = ok(hw.memory.used);
      const usable = ok(hw.memory.usable);
      const ram = installed ? `${fmtBytes(installed)}${kind ? ` ${kind}` : ""}` : valText(hw.memory.installed);
      const usedText = used !== undefined && usable ? `${fmtNumber((used / usable) * 100)} % belegt` : "";
      rows.push(kvLine("Arbeitsspeicher", ram, { title: usedText ? `${ram} · ${usedText}` : ram }));
      const slots = slotsText(mods);
      // kurzer Wert in der Karte, der lange Satz im Tooltip
      rows.push(kvLine("RAM-Slots", slots === MEMORY_SOLDERED_TEXT ? "fest verbaut" : slots ?? valText(hw.memory.modules), { title: slots ?? "" }));
    } else {
      const err = info.error("hardware");
      rows.push(kvLine("Prozessor", pending(err)), kvLine("Arbeitsspeicher", pending(err)), kvLine("RAM-Slots", pending(err)));
    }
    if (sys) {
      const w = sys.windows;
      rows.push(kvLine("Laufzeit", valText(w.uptimeSec, fmtUptime), { title: w.fastStartup ? "Schnellstart ist an: Herunterfahren zählt nicht als Neustart." : undefined }));
      const act = w.activation.s === "ok" ? activationLabel(w.activation.v) : null;
      // wie in der Vorlage: farbiger Text ohne Punkt
      rows.push(kvLine("Aktivierung", act ? h("span", { class: act.kind === "off" ? "dim" : `tag-${act.kind}` }, act.text) : valText(w.activation)));
    } else {
      const err = info.error("system");
      rows.push(kvLine("Laufzeit", pending(err)), kvLine("Aktivierung", pending(err)));
    }
    replaceChildren(systemCard.body, ...rows);
  };

  // --- Temperaturen: EINE Messung beim Öffnen, kein Polling ---------------------------------------
  let tempsPending = false;
  let tempsAt: Date | null = null;
  /** Wert gross (CPU) oder normal, mit Wort und Farbe nur bei warm/heiss, darunter der Balken. */
  const tempRows = (label: string, r: TempReading, big: boolean, tip?: string): HTMLElement[] => {
    const word = tempWord(r.level);
    const cls = r.level === "hot" ? "tag-err" : r.level === "warm" ? "tag-warn" : "";
    const value = h("span", { class: cls }, word ? h("span", { class: "dash-temp-word" }, `${word} `) : null, fmtTemp(r.value));
    const bar = tempBar(r);
    return [
      kvLine(label, value, { big, title: tip ? `${tip}: ${fmtTemp(r.value)}${word ? ` (${word})` : ""}` : undefined }),
      bar ? progress(bar.fraction, { kind: bar.kind, label: `${label} ${fmtTemp(r.value)}` }) : h("span"),
    ];
  };
  const renderTemps = (snap: TempsSnapshot | null, err?: string) => {
    if (!snap) return replaceChildren(tempCard.body, kvLine("CPU", pending(err)));
    const rows: HTMLElement[] = [];
    const sources: string[] = [];
    const c = snap.cpu;
    if (c?.temp.s === "ok") {
      rows.push(...tempRows(c.tempLabel ?? "CPU", c.temp.v, true, c.tempNote ?? undefined));
      sources.push("PawnIO");
    } else {
      // gut sichtbarer Hinweis mit Grund statt der Zahl
      const why = c?.needsDriver ? CPU_DRIVER_TEXT : c?.temp.s === "admin" ? CPU_ADMIN_TEXT : c?.temp.s === "na" ? c.temp.why : "Kein Sensor gefunden.";
      const short = c?.needsDriver ? "PawnIO fehlt (optional)" : c?.temp.s === "admin" ? "nur mit Adminrechten" : "nicht verfügbar";
      rows.push(
        h(
          "div",
          { class: "dash-hint", title: why },
          h("span", { class: "dash-hint-icon warn-text" }, icon("shield")),
          h("span", { class: "dash-hint-text" }, h("strong", {}, "CPU-Temperatur: "), short, " ", linkButton("Temps öffnen →", () => nav.show("temps"), why)),
        ),
      );
    }
    // Grafik nur mit eigenem Sensor (integrierte Grafik teilt den CPU-Sensor – keine Zeile)
    const g = (ok(snap.gpus) ?? []).find((x) => !x.integrated && x.temp.s === "ok");
    if (g && g.temp.s === "ok") {
      rows.push(...tempRows("Grafik", g.temp.v, false, g.name));
      sources.push(g.source === "nvml" ? "NVIDIA" : "Windows");
    }
    const drives = (ok(snap.drives) ?? []).flatMap((d) => (d.temp.s === "ok" ? [{ d, t: d.temp.v }] : []));
    const warmest = drives.reduce<(typeof drives)[number] | null>((a, x) => (!a || x.t.value > a.t.value ? x : a), null);
    if (warmest) {
      rows.push(...tempRows(drives.length > 1 ? "Laufwerk (wärmstes)" : "Laufwerk", warmest.t, false, ok(warmest.d.model)));
      if (!sources.includes("Windows")) sources.push("Windows");
    } else rows.push(kvLine("Laufwerk", unavailable("Kein Laufwerk meldet eine Temperatur.")));
    const at = tempsAt ? `Stand ${fmtClockTime(tempsAt)}` : "";
    const foot = [sources.length ? `Quelle: ${sources.join(", ")}` : "", at].filter(Boolean).join(" · ");
    rows.push(h("div", { class: "card-foot dim dash-foot-line", title: foot }, foot));
    replaceChildren(tempCard.body, ...rows);
  };
  const loadTemps = () => {
    if (tempsPending) return;
    tempsPending = true;
    // nicht blockierend: die Karte zeigt „lädt …“, bis die Messung zurück ist
    temps
      .measureOnce()
      .then((s) => {
        tempsAt = new Date();
        renderTemps(s);
      })
      .catch((e) => renderTemps(null, errorText(e)))
      .finally(() => (tempsPending = false));
  };
  renderTemps(temps.last());

  // --- Netzwerk ------------------------------------------------------------------------------------
  const healthLink = linkButton("Netz-Health prüfen →", () => nav.startHealth(), "Health-Check im Modul Netz starten");
  const renderNet = () => {
    const a = primaryAdapter();
    replaceChildren(
      netCard.right,
      state.loading && !state.adapters.length ? statusText("off", "lädt …") : a ? statusText("ok", "Verbunden") : statusText("err", "Kein Netz"),
    );
    const dash = () => h("span", { class: "dim" }, "–");
    const foot = h("div", { class: "card-foot" }, healthLink);
    if (!a) {
      replaceChildren(
        netCard.body,
        kvLine("Adapter", h("span", { class: "dim" }, state.loading ? "lädt …" : "keiner mit Standardgateway")),
        kvLine("IPv4", dash()),
        kvLine("Gateway", dash()),
        kvLine("DNS", dash()),
        foot,
      );
      return;
    }
    const wifi = wifiFor(a);
    const v4 = a.ipv4[0];
    const prefix = v4 ? maskToPrefix(v4.subnetMask) : null;
    const gw = ipv4Gateway(a) ?? a.gateways[0];
    const dns = ipv4Dns(a)[0] ?? a.dnsServers[0];
    const adapterText = wifi?.connected && wifi.ssid ? `${a.name} · ${wifi.ssid}` : a.name;
    replaceChildren(
      netCard.body,
      kvLine("Adapter", adapterText, { title: `${adapterText} – ${a.description}` }),
      kvLine("IPv4", v4 ? h("span", {}, copyable(v4.address), prefix !== null ? h("span", { class: "dim" }, ` /${prefix}`) : null) : dash(), { title: v4 ? `${v4.address}${prefix !== null ? `/${prefix}` : ""}` : "" }),
      kvLine("Gateway", gw ? copyable(gw) : dash(), { title: gw ?? "" }),
      kvLine("DNS", dns ? copyable(dns) : dash(), { title: dns ?? "" }),
      foot,
    );
  };

  // --- Speicher: C: mit Balken, SMART-Status, Geschrieben ------------------------------------------
  let smart: Val<SmartDetails> | null = null;
  let smartFor: number | null = null;
  const renderStorage = () => {
    const st = info.get("storage");
    if (!st) return replaceChildren(storageCard.body, kvLine("Systemlaufwerk", pending(info.error("storage"))));
    const vols = ok(st.volumes) ?? [];
    const sys = vols.find((v) => v.system) ?? vols[0];
    if (!sys) return replaceChildren(storageCard.body, kvLine("Systemlaufwerk", valText(st.volumes)));
    const rows: HTMLElement[] = [];
    const u = usageOf(sys);
    const k = u === null ? "ok" : usageKind(u);
    rows.push(kvLine(`${sys.letter} (System)`, h("span", { class: k !== "ok" ? `tag-${k}` : "" }, volumeUsedText(sys))));
    if (u !== null) rows.push(progress(u, { kind: k === "ok" ? undefined : k, label: `Belegung ${sys.letter}` }));
    if (sys.diskIndex === null) {
      rows.push(kvLine("SMART-Status", unavailable("Das Systemlaufwerk lässt sich keinem physischen Laufwerk zuordnen.")));
    } else {
      const s = smartStatus(smartFor === sys.diskIndex ? smart : null);
      rows.push(kvLine("SMART-Status", s.kind === "off" ? h("span", { class: "dim" }, s.text) : h("span", { class: `tag-${s.kind}` }, s.text), { title: s.title }));
      // „Geschrieben“ nur, wenn das Laufwerk den Wert meldet (NVMe) – sonst entfällt die Zeile
      const written = smartFor === sys.diskIndex ? writtenText(smart) : null;
      if (written) rows.push(kvLine("Geschrieben", written, { title: "Vom Laufwerk gemeldete Datenmenge, die je geschrieben wurde." }));
    }
    replaceChildren(storageCard.body, ...rows);
    // SMART einmal beim Öffnen laden (schnell, ohne PowerShell; ohne die Seite aufzuhalten)
    if (sys.diskIndex !== null && smartFor !== sys.diskIndex) {
      const idx = sys.diskIndex;
      smartFor = idx;
      smart = null;
      void loadSmart(idx).then((v) => {
        if (smartFor !== idx) return;
        smart = v;
        renderStorage();
      });
    }
  };

  // --- Akku ------------------------------------------------------------------------------------------
  const renderBattery = () => {
    const present = info.get("batteryPresent");
    const was = batteryCard.el.hidden;
    batteryCard.el.hidden = present !== true;
    if (was !== batteryCard.el.hidden) layout();
    if (!present) return;
    const bi = info.get("battery");
    const b = bi && ok(bi.batteries)?.[0];
    if (!bi || !b) return replaceChildren(batteryCard.body, kvLine("Zustand", bi ? valText(bi.batteries) : pending(info.error("battery"))));
    const hl = ok(b.health);
    const rows: HTMLElement[] = [];
    if (hl) {
      const r = batteryRating(hl.percent);
      // nur wenn der Zustand nicht gut ist, steht das farbige Wort neben dem Wert
      const value = h("span", {}, r.kind !== "ok" ? h("span", { class: `dash-temp-word tag-${r.kind}` }, `${r.label} `) : null, `${fmtNumber(hl.percent)} %`);
      rows.push(kvLine("Zustand", value, { big: true, title: `${r.label}: ${r.sentence}` }));
      rows.push(progress(hl.percent / 100, { kind: r.kind === "ok" ? undefined : r.kind, label: "Akkuzustand" }));
    } else {
      rows.push(kvLine("Zustand", valText(b.health)));
    }
    const full = ok(b.fullMwh);
    const design = ok(b.designMwh);
    rows.push(kvLine("Kapazität", full && design ? `${fmtNumber(full / 1000, 1)} von ${fmtWh(design)}` : valText(b.fullMwh, fmtWh)));
    rows.push(kvLine("Ladezyklen", b.cycles.s === "ok" ? fmtNumber(b.cycles.v) : h("span", { class: "dim" }, "nicht gemeldet")));
    replaceChildren(batteryCard.body, ...rows);
  };

  // --- Letzte Checks (nur das gespeicherte Ergebnis dieses Geräts – startet nie von selbst) -------
  const startChecks = () => nav.startChecks();
  const checksFoot = h(
    "div",
    { class: "card-foot dash-actions" },
    tbutton("Checks starten", { primary: true, onclick: startChecks, title: "Ins Modul Checks wechseln und die Prüfung starten" }),
    tbutton("Details", { onclick: () => nav.show("checks"), title: "Im Modul Checks öffnen" }),
  );
  const renderChecks = () => {
    const r = checks.last();
    if (!r) return replaceChildren(checksCard.body, h("span", { class: "dim" }, "lädt …"), checksFoot);
    const lines: HTMLElement[] = [];
    if (!r.checks) {
      replaceChildren(checksCard.right);
      lines.push(h("div", { class: "dash-check" }, statusDot("off"), h("span", {}, "Noch nicht geprüft")));
    } else {
      replaceChildren(checksCard.right, h("span", { class: "dim", title: `Geprüft am ${fmtDateTime(r.checks.at)}` }, checksWhen(r.checks.at)));
      for (const l of checkLines(r.checks.findings, state.windows?.isWin11 ?? true)) {
        lines.push(h("div", { class: "dash-check", title: l.title ?? "" }, statusDot(l.kind), h("span", { class: "dash-check-text" }, l.text)));
      }
    }
    // Kühlungs-Check nur, wenn er etwas zu sagen hat (Hinweis/Problem)
    const c = r.cooling;
    if (c && (c.status === "problem" || c.status === "hint")) {
      lines.push(h("div", { class: "dash-check", title: c.explain }, statusDot(c.status === "problem" ? "err" : "warn"), h("span", { class: "dash-check-text" }, `Kühlung: ${c.verdict}`)));
    }
    replaceChildren(checksCard.body, ...lines, checksFoot);
  };
  checks.onChange(renderChecks);
  renderChecks();

  // --- Leistung (nur lesen: Modus, Energie, Autostart) ---------------------------------------------
  const renderPerf = () => {
    const st = perf.state();
    if (!st) return replaceChildren(perfCard.body, kvLine("Modus", pending(perf.error() ? "nicht verfügbar" : undefined)));
    // Autostart kurz („8 an · 2 aus“), der volle Satz im Tooltip
    const on = st.startup.filter((e) => e.enabled === true).length;
    const off = st.startup.filter((e) => e.enabled === false).length;
    replaceChildren(
      perfCard.body,
      kvLine("Modus", currentModeText(st)),
      kvLine("Energie", powerSummary(st)),
      kvLine("Autostart", `${on} an · ${off} aus`, { title: startupSummary(st.startup) }),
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
    else if (k === "storage") renderStorage();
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
    if (force) smartFor = null; // SMART des Systemlaufwerks neu lesen
    info.load("storage", force).catch(quiet);
    info
      .load("batteryPresent", force)
      .then((has) => (has ? info.load("battery", force) : undefined))
      .catch(quiet);
    loadTemps();
    void checks.load();
    void perf.load(force);
  };

  return {
    el: view,
    // Erst wenn die Übersicht sichtbar wird – und im nächsten Frame, damit das Fenster zuerst steht
    activate: () =>
      requestAnimationFrame(() => {
        layout();
        load(false);
      }),
    deactivate: () => {},
    refresh: () => {
      if (smartFor !== null) void loadSmart(smartFor, true);
      load(true);
    },
  };
}
