// Karte „Kühlungs-Check“ im Modul Checks – eigener Knopf, nie Teil von „Prüfung starten“,
// nie automatisch.
//
// Ablauf: 10 s Ruhewert → 1/3/5 min Volllast → 30 s Abkühlen. Die Last erzeugt das Backend
// (ein Thread pro logischem Prozessor, niedrige Priorität, checks/cooling.rs). Diese Seite fragt
// jede Sekunde den Zustand ab – das hält zugleich den Watchdog im Backend wach: kommt 5 s lang
// keine Abfrage, stoppt das Backend die Last von selbst.
//
// Sofortiger Stopp über cooling_stop bei: Abbrechen, Modulwechsel, Kompaktmodus, Fenster
// minimiert/verdeckt (visibilitychange). Beim Beenden stoppt lib.rs (RunEvent::Exit).
import { backend, errorText } from "../../api";
import { checks } from "../../checkstore";
import { COOLING_BASELINE_S, COOLING_COOLDOWN_S, COOLING_END_TEXT, COOLING_MINUTES, COOLING_POLL_MS, coolingRows, fmtC, fmtClock, fmtRemaining, phaseLabel, STATUS_LABEL, statusKind } from "../../checksutil";
import type { CoolingAvailability, CoolingResult, CoolingSample, CoolingState } from "../../checktypes";
import { h, replaceChildren } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { status } from "../../ui/statusbar";
import { choice, kvRow, noticeBox, panel, progress, statusText, tbutton } from "../../ui/widgets";
import { adminTempNotice, installButton, onPawnioChange } from "../pawnio";

const SVG = "http://www.w3.org/2000/svg";
const CHART_W = 600;
const CHART_H = 140;
/** Temperatur-Achse des Verlaufs (°C) */
const T_MIN = 20;
const T_MAX = 110;

export const COOLING_INTRO =
  "Prüft, ob die Kühlung unter Volllast mithält: Sys-Conf lastet den Prozessor einige Minuten voll aus und misst Temperatur und Takt. " +
  "Läuft nur auf Klick und nie zusammen mit „Prüfung starten“.";
export const COOLING_SHORT_HINT = "1 Minute findet nur grobe Probleme (z. B. verstopfter Lüfter). Aussagekräftiger: 5 Minuten am Netzteil.";

// ---- Bausteine (auch für die Galerie) ------------------------------------------------

/** Ergebnis eines Laufs: Status (Punkt UND Wort) + Urteil, Erklärung, Kennzahlen, Was tun. */
export function coolingResultView(r: CoolingResult, title = "Letztes Ergebnis"): HTMLElement {
  const steps = r.steps.length && r.status !== "good" ? h("div", { class: "chk-todo" }, h("div", { class: "sub-head" }, "Was tun"), h("ol", { class: "chk-steps" }, ...r.steps.map((s) => h("li", {}, s)))) : null;
  return h(
    "div",
    { class: "cool-result" },
    h("div", { class: "sub-head" }, title),
    h("div", { class: "cool-verdict" }, statusText(statusKind(r.status), STATUS_LABEL[r.status]), h("strong", {}, r.verdict)),
    h("div", { class: "chk-explain" }, r.explain),
    h("div", { class: "kv-compact-wide" }, ...coolingRows(r).slice(1).map((row) => kvRow(row.label, row.value))),
    steps,
  );
}

/** Gesperrt: Grund + passender Ausweg (Adminrechte → Fix-A-Hinweis, PawnIO → Installieren). */
export function coolingBlocked(a: CoolingAvailability): HTMLElement {
  if (a.reason === "admin") return adminTempNotice("checks", "Ohne CPU-Temperatur ist kein Kühlungs-Check möglich.");
  if (a.reason === "pawnio")
    return noticeBox({
      kind: "info",
      icon: "temp",
      title: "Für den Kühlungs-Check fehlt die CPU-Temperatur",
      text: `${a.text} Die CPU-Temperatur liest Sys-Conf über die optionale Komponente PawnIO (Seite Temps).`,
      actions: [installButton()],
    });
  return h("p", { class: "dim" }, a.text || "Für diesen Prozessor kann Sys-Conf die Temperatur nicht lesen – darum ist kein Kühlungs-Check möglich.");
}

/** Inhalt des Start-Dialogs (Sheet). */
export function coolingStartSheet(minutes: number, onBattery: boolean, onStart: () => void, onCancel: () => void): HTMLElement {
  return h(
    "div",
    { class: "sheet-main" },
    h("div", { class: "sheet-title" }, "Kühlungs-Check starten?"),
    h(
      "p",
      {},
      `Sys-Conf lastet den Prozessor ${minutes === 1 ? "1 Minute" : `${minutes} Minuten`} voll aus und misst dabei Temperatur und Takt ` +
        `(vorher ${COOLING_BASELINE_S} s Ruhewert, danach ${COOLING_COOLDOWN_S} s Abkühlen).`,
    ),
    h(
      "ul",
      { class: "sheet-list" },
      h("li", {}, "Die Lüfter werden laut – das ist gewollt."),
      h("li", {}, "Vorher Arbeit speichern: andere Programme werden in dieser Zeit langsam."),
      h("li", {}, "Notebook auf eine harte, ebene Unterlage stellen (nicht aufs Bett, nicht auf die Knie)."),
      h("li", {}, "Diese Seite offen lassen – Modulwechsel, Minimieren oder Schliessen bricht sofort ab."),
      h("li", {}, "Sys-Conf bricht selbst ab, wenn der Prozessor 10 Sekunden lang an seiner Temperaturgrenze ist."),
    ),
    onBattery ? h("p", { class: "sheet-warn" }, icon("warning"), h("strong", {}, "Das Gerät läuft auf Akku. Bitte das Netzteil anschliessen – auf Akku drosseln viele Notebooks absichtlich, das verfälscht das Ergebnis.")) : null,
    h("div", { class: "dialog-actions" }, tbutton("Abbrechen", { onclick: onCancel }), tbutton("Volllast starten", { primary: true, onclick: onStart })),
  );
}

function askStart(minutes: number, onBattery: boolean): Promise<boolean> {
  return new Promise((resolve) => {
    const close = (ok: boolean) => {
      document.removeEventListener("keydown", onKey, true);
      backdrop.remove();
      resolve(ok);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        close(false);
      }
    };
    const main = coolingStartSheet(minutes, onBattery, () => close(true), () => close(false));
    const box = h("div", { class: "sheet sheet-wide", role: "dialog", "aria-modal": "true", "aria-label": "Kühlungs-Check starten" }, h("div", { class: "sheet-icon ic-dark" }, icon("warning")), main);
    const backdrop = h("div", { class: "dialog-backdrop" }, box);
    backdrop.addEventListener("mousedown", (e) => {
      if (e.target === backdrop) close(false);
    });
    document.addEventListener("keydown", onKey, true);
    document.body.append(backdrop);
    // Fokus auf „Abbrechen“: Volllast startet nie aus Versehen mit Enter
    (main.querySelector(".dialog-actions .btn") as HTMLButtonElement | null)?.focus();
  });
}

/** Verlauf Temperatur + Takt als SVG (ohne Bibliothek, Farben aus styles.css). */
export function coolingChart(): { el: HTMLElement; draw(samples: CoolingSample[], total: number, minutes: number, limit: number): void } {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", `0 0 ${CHART_W} ${CHART_H}`);
  svg.setAttribute("preserveAspectRatio", "none");
  svg.setAttribute("class", "cool-chart");
  svg.setAttribute("aria-hidden", "true");
  const mk = (tag: string, cls: string) => {
    const e = document.createElementNS(SVG, tag);
    e.setAttribute("class", cls);
    e.setAttribute("vector-effect", "non-scaling-stroke");
    svg.append(e);
    return e;
  };
  const phase1 = mk("line", "cool-phase");
  const phase2 = mk("line", "cool-phase");
  const limitLine = mk("line", "cool-limit");
  const clockPath = mk("path", "cool-clock");
  const tempPath = mk("path", "cool-temp");
  const el = h(
    "div",
    { class: "cool-chart-wrap" },
    svg,
    h("div", { class: "cool-legend small" }, h("span", { class: "cool-key cool-key-temp" }, "Temperatur"), h("span", { class: "cool-key cool-key-clock" }, "Takt"), h("span", { class: "cool-key cool-key-limit" }, "Grenze")),
  );

  const vline = (l: Element, x: number) => {
    l.setAttribute("x1", String(x));
    l.setAttribute("x2", String(x));
    l.setAttribute("y1", "0");
    l.setAttribute("y2", String(CHART_H));
  };
  const path = (pts: [number, number][]) => pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join("");

  return {
    el,
    draw(samples, total, minutes, limit) {
      const x = (t: number) => (Math.min(t, total) / Math.max(1, total)) * CHART_W;
      const yT = (c: number) => CHART_H - ((Math.min(T_MAX, Math.max(T_MIN, c)) - T_MIN) / (T_MAX - T_MIN)) * CHART_H;
      const maxClock = Math.max(1000, ...samples.map((s) => s.clock ?? 0)) * 1.1;
      const yC = (m: number) => CHART_H - (m / maxClock) * CHART_H;
      vline(phase1, x(COOLING_BASELINE_S * 1000));
      vline(phase2, x((COOLING_BASELINE_S + minutes * 60) * 1000));
      limitLine.setAttribute("x1", "0");
      limitLine.setAttribute("x2", String(CHART_W));
      limitLine.setAttribute("y1", String(yT(limit)));
      limitLine.setAttribute("y2", String(yT(limit)));
      // Lücken (kein Messwert) unterbrechen die Linie nicht künstlich – sie werden ausgelassen
      tempPath.setAttribute("d", path(samples.filter((s) => s.temp != null).map((s) => [x(s.t), yT(s.temp!)])));
      clockPath.setAttribute("d", path(samples.filter((s) => s.clock != null).map((s) => [x(s.t), yC(s.clock!)])));
    },
  };
}

/** Anzeige während des Laufs (auch für die Galerie). */
export function coolingLive(onCancel: () => void): { el: HTMLElement; update(s: CoolingState, all: CoolingSample[]): void } {
  const phase = h("strong", {});
  const remaining = h("span", {});
  const bar = progress(0, { label: "Fortschritt", inline: true });
  const big = h("span", { class: "temp-big" }, "–");
  const clock = h("span", { class: "dim" });
  const limit = h("span", { class: "dim small" });
  const chart = coolingChart();
  const cancel = tbutton("Abbrechen", { primary: true, cls: "btn-big", onclick: onCancel, title: "Last sofort beenden (wird nicht bewertet)" });
  const battery = h("p", { class: "tag-warn small" }, "Läuft auf Akku – das Ergebnis kann verfälscht sein.");
  battery.hidden = true;
  const el = h(
    "div",
    { class: "cool-live" },
    h("div", { class: "cool-live-head" }, phase, remaining, bar),
    h("div", { class: "cool-live-now" }, big, h("div", { class: "cool-live-side" }, clock, limit)),
    chart.el,
    battery,
    h("div", { class: "panel-actions" }, cancel),
  );
  return {
    el,
    update(s, all) {
      phase.textContent = phaseLabel(s.phase);
      remaining.textContent = `noch ${fmtRemaining(s.total - s.elapsed)}`;
      (bar.querySelector(".progress-fill") as HTMLElement).style.width = `${Math.round((s.elapsed / Math.max(1, s.total)) * 100)}%`;
      const lastS = all.at(-1);
      big.textContent = fmtC(lastS?.temp);
      clock.textContent = `Takt ${fmtClock(lastS?.clock)}`;
      limit.textContent = s.limit ? `Abbruch bei ${fmtC(s.limit)} (10 s lang)` : "";
      battery.hidden = !s.onBattery;
      chart.draw(all, s.total, s.minutes, s.limit || 100);
    },
  };
}

// ---- Karte ------------------------------------------------------------------------------

export interface CoolingCard {
  el: HTMLElement;
  activate(): void;
  deactivate(): void;
  /** Für die Palette „kühlung“: Karte zeigen, Dialog öffnen */
  start(): void;
  /** Läuft gerade ein Kühlungs-Check? (dann keine „Prüfung starten“) */
  running(): boolean;
}

export function createCoolingCard(): CoolingCard {
  const card = panel("KÜHLUNGS-CHECK", { cls: "cool-card" });
  let minutes: number = COOLING_MINUTES[0];
  let avail: CoolingAvailability | null = null;
  let active = false;
  let running = false;
  let gen = 0;
  let timer = 0;
  let samples: CoolingSample[] = [];
  let live: ReturnType<typeof coolingLive> | null = null;
  /** Meldung nach einem Abbruch (bleibt stehen, bis neu gestartet wird) */
  let endNote: string | null = null;

  const startBtn = tbutton("Kühlungs-Check starten …", { primary: true, icon: "temp", onclick: () => void begin() });
  const dur = choice(
    COOLING_MINUTES.map((m) => ({ value: m as number, label: `${m} min` })),
    minutes,
    (v) => (minutes = v),
  );

  const renderIdle = () => {
    const last = checks.last()?.cooling ?? null;
    const ok = !!avail?.available;
    startBtn.disabled = !ok;
    startBtn.title = ok ? "" : (avail?.text ?? "wird geprüft …");
    replaceChildren(
      card.body,
      h("p", { class: "cool-intro" }, COOLING_INTRO),
      avail && !ok ? coolingBlocked(avail) : null,
      h("div", { class: "cool-controls" }, h("span", { class: "dim" }, "Dauer Volllast"), dur.el, startBtn),
      h("p", { class: "dim small" }, COOLING_SHORT_HINT),
      avail?.onBattery && ok ? h("p", { class: "tag-warn small" }, "Das Gerät läuft auf Akku – für ein aussagekräftiges Ergebnis das Netzteil anschliessen.") : null,
      endNote ? h("p", { class: "cool-end" }, statusText("off", endNote)) : null,
      last ? coolingResultView(last) : h("p", { class: "dim" }, "Noch kein Kühlungs-Check auf diesem Gerät."),
    );
  };

  const refreshAvail = async () => {
    try {
      avail = await backend.coolingStatus();
    } catch (e) {
      avail = { available: false, reason: "unsupported", text: errorText(e), onBattery: false, running: false };
    }
    if (!active) return;
    if (avail.running && !running) resume();
    else if (!running) renderIdle();
  };

  const stopPolling = () => {
    gen++;
    window.clearTimeout(timer);
  };

  const finish = (s: CoolingState) => {
    running = false;
    stopPolling();
    live = null;
    const r = s.result;
    if (r && (r.end === "done" || r.end === "limit")) {
      endNote = null;
      checks.setCooling(r);
      status(`Kühlungs-Check: ${r.verdict}`, r.status === "good" ? "ok" : r.status === "problem" ? "error" : "info", "checks");
    } else {
      endNote = r ? COOLING_END_TEXT[r.end] : "Abgebrochen – nicht bewertet.";
      status(`Kühlungs-Check: ${endNote}`, "info", "checks");
    }
    renderIdle();
  };

  const poll = async (my: number) => {
    if (my !== gen) return;
    let s: CoolingState | null = null;
    try {
      s = await backend.coolingPoll(samples.length);
    } catch (e) {
      status(errorText(e), "error");
    }
    if (my !== gen) return;
    if (!s) {
      running = false;
      renderIdle();
      return;
    }
    samples.push(...s.samples);
    live?.update(s, samples);
    if (!s.running) {
      finish(s);
      return;
    }
    timer = window.setTimeout(() => void poll(my), COOLING_POLL_MS);
  };

  const resume = () => {
    running = true;
    endNote = null;
    samples = [];
    live = coolingLive(() => void stop("user"));
    replaceChildren(card.body, live.el);
    stopPolling();
    void poll(gen);
  };

  async function begin(): Promise<void> {
    if (running || !avail?.available) return;
    if (checks.running()) {
      status("Bitte warten, bis „Prüfung starten“ fertig ist.");
      return;
    }
    if (!(await askStart(minutes, avail.onBattery))) return;
    if (!active || document.hidden) return;
    try {
      await backend.coolingStart(minutes);
    } catch (e) {
      status(errorText(e), "error");
      return;
    }
    resume();
  }

  async function stop(reason: "user" | "hidden"): Promise<void> {
    if (!running) return;
    try {
      await backend.coolingStop(reason);
    } catch {
      /* Watchdog im Backend stoppt spätestens nach 5 s */
    }
    // Die nächste Abfrage holt das Ende ab; ist die Seite weg, gleich aufräumen
    if (!active || document.hidden) {
      running = false;
      stopPolling();
      endNote = reason === "user" ? COOLING_END_TEXT.user : COOLING_END_TEXT.hidden;
      live = null;
    }
  }

  document.addEventListener("visibilitychange", () => {
    if (document.hidden && running) void stop("hidden");
    else if (!document.hidden && active && !running) void refreshAvail();
  });
  // PawnIO installiert/entfernt → Verfügbarkeit neu prüfen
  onPawnioChange(() => {
    if (active && !running) void refreshAvail();
  });
  checks.onChange(() => {
    if (active && !running) renderIdle();
  });

  renderIdle();

  return {
    el: card.el,
    activate() {
      if (active) return;
      active = true;
      renderIdle();
      void refreshAvail().then(() => {
        if (backend.coolingMockAutostart() && !running && avail?.available) void backend.coolingStart(1).then(resume);
      });
    },
    deactivate() {
      if (!active) return;
      active = false;
      if (running) void stop("hidden");
    },
    start() {
      card.el.scrollIntoView({ block: "nearest" });
      void begin();
    },
    running: () => running,
  };
}
