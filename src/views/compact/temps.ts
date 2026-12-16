// Kompaktansicht „Temps“ (Etappe 7): CPU, Grafik und wärmstes Laufwerk im kleinen Fenster.
// Jeder Wert gross, Farbe + Wort nur bei „warm“/„heiss“, Mini-Verlauf der letzten 60 s.
//
// Messen wie auf der Seite Temps: ein Backend-Befehl pro Runde (temps_read, keep: true),
// setTimeout-Kette mit Generationszähler, beim Anhalten temps_release. Ob gemessen wird,
// entscheidet der Kompakt-Host (compactPollers): nur sichtbar, nie zusammen mit dem Netz-Ping.
// Der Verlauf liegt in tempstore.ts unter denselben Schlüsseln wie auf der Seite Temps –
// darum läuft er beim Wechsel gross ↔ klein weiter.
import { backend, errorText } from "../../api";
import { compactCpu, compactDrive, compactGpu, compactLevel, type CompactTemp } from "../../compactutil";
import { CPU_GPU_INTERVAL_MS, dueGroups, fmtTemp, HISTORY_MS, limitsText, sensorKey, sparkPath, type Group } from "../../tempsutil";
import { temps } from "../../tempstore";
import type { TempsSnapshot } from "../../temptypes";
import { h, replaceChildren } from "../../ui/dom";
import { status } from "../../ui/statusbar";
import { panel, tbutton } from "../../ui/widgets";
import { sparkline } from "../temps/sensor";

const SPARK_W = 160;
const SPARK_H = 32;

interface Line {
  el: HTMLElement;
  set(t: CompactTemp, now: number): void;
  redraw(now: number): void;
}

/** Eine Zeile: Name + Unterzeile · grosse Zahl (+ Wort) · Mini-Verlauf. (Auch für die Galerie.) */
export function compactTempLine(onPage: () => void): Line {
  const label = h("div", { class: "ct-label" });
  const sub = h("div", { class: "ct-sub dim" });
  const big = h("span", { class: "ct-big" }, "–");
  const word = h("span", { class: "ct-word" });
  const reason = h("span", { class: "ct-reason dim" });
  const pageBtn = tbutton("Öffnen", { small: true, title: "Zur normalen Ansicht (Temps)", onclick: onPage });
  pageBtn.hidden = true;
  const spark = sparkline();
  const sparkHost = h("div", { class: "ct-spark", title: "Verlauf der letzten 60 Sekunden" }, spark.el);
  const el = h("div", { class: "ct-row" }, h("div", { class: "ct-name" }, label, sub), h("div", { class: "ct-now" }, big, word, reason, pageBtn), sparkHost);
  let key: string | null = null;

  const redraw = (now: number) => {
    spark.draw(key ? sparkPath(temps.history(key).samples(now), now, SPARK_W, SPARK_H, HISTORY_MS) : "");
  };
  return {
    el,
    redraw,
    set(t, now) {
      key = t.key;
      label.textContent = t.label;
      sub.textContent = t.sub ?? "";
      sub.title = t.sub ?? "";
      sub.hidden = !t.sub;
      const lv = compactLevel(t.reading);
      if (t.reading) {
        big.textContent = fmtTemp(t.reading.value);
        big.className = `ct-big tag-${lv.kind}`;
        big.title = limitsText(t.reading.limits);
        big.hidden = false;
        word.textContent = lv.word ?? "";
        word.className = `ct-word tag-${lv.kind}`;
        word.hidden = !lv.word;
        reason.hidden = true;
        pageBtn.hidden = true;
      } else {
        big.hidden = true;
        word.hidden = true;
        reason.hidden = false;
        reason.textContent = t.reason ?? "–";
        reason.title = t.detail ?? "";
        pageBtn.hidden = !t.needsPage;
      }
      sparkHost.hidden = !t.reading && !key;
      redraw(now);
    },
  };
}

export interface CompactTempsView {
  el: HTMLElement;
  /** Ansicht gezeigt/verlassen (Verlauf beginnt bzw. endet – ausser bei Übergabe). */
  enter(): void;
  leave(): void;
  /** Messen ja/nein (vom Host: sichtbar und diese Ansicht aktiv). */
  run(on: boolean): void;
}

/** `footer` = Umschalter Netz/Temps + „Normal“ (vom Host); `onPage` = zur Seite Temps. */
export function createCompactTemps(footer: HTMLElement, onPage: () => void): CompactTempsView {
  const cpu = compactTempLine(onPage);
  const gpu = compactTempLine(onPage);
  const drive = compactTempLine(onPage);
  const body = h("div", { class: "ct-body" }, cpu.el, gpu.el, drive.el);
  const el = panel("TEMPERATUREN", { cls: "compact-temps" }, body, footer).el;

  const render = (snap: TempsSnapshot | null, now: number) => {
    cpu.set(compactCpu(snap), now);
    gpu.set(compactGpu(snap), now);
    drive.set(compactDrive(snap), now);
  };
  render(temps.last(), Date.now());

  /** Verlauf ALLER Sensoren weiterführen (gleiche Schlüssel wie die Seite Temps). */
  const record = (s: TempsSnapshot, now: number) => {
    if (s.cpu) temps.history(sensorKey.cpu()).add(now, s.cpu.temp.s === "ok" ? s.cpu.temp.v.value : null);
    if (s.gpus?.s === "ok") s.gpus.v.forEach((g, i) => g.temp.s === "ok" && temps.history(sensorKey.gpu(i, g.name)).add(now, g.temp.v.value));
    if (s.drives?.s === "ok") for (const d of s.drives.v) if (d.temp.s === "ok") temps.history(sensorKey.drive(d.index)).add(now, d.temp.v.value);
  };

  let gen = 0;
  let timer: number | undefined;
  let running = false;
  let last: Partial<Record<Group, number>> = {};
  const enabled: Group[] = ["cpu", "gpu", "drives"];

  const round = async (my: number) => {
    if (my !== gen) return;
    const started = Date.now();
    const due = dueGroups(started, last, enabled);
    if (due.length) {
      try {
        const snap = await backend.tempsRead({ cpu: due.includes("cpu"), gpu: due.includes("gpu"), drives: due.includes("drives"), zones: false, keep: true });
        if (my !== gen) return; // inzwischen angehalten
        for (const g of due) last[g] = started;
        const now = Date.now();
        temps.note(snap);
        record(snap, now);
        render(temps.last(), now);
      } catch (e) {
        if (my !== gen) return;
        status(errorText(e), "error");
      }
    }
    const wait = Math.max(100, CPU_GPU_INTERVAL_MS - (Date.now() - started));
    timer = window.setTimeout(() => void round(my), wait);
  };

  /** Lücke im Verlauf, damit die Linie nicht über eine Pause gezogen wird. */
  const markGap = (now: number) => {
    for (const k of Object.keys(temps.stats())) temps.history(k).add(now, null);
  };

  return {
    el,
    enter() {
      temps.begin();
      replaceChildren(body, cpu.el, gpu.el, drive.el);
      render(temps.last(), Date.now());
    },
    leave() {
      temps.end();
    },
    run(on) {
      if (on === running) return;
      running = on;
      gen++;
      window.clearTimeout(timer);
      if (on) {
        last = {};
        markGap(Date.now());
        void round(gen);
      } else {
        const now = Date.now();
        cpu.redraw(now);
        gpu.redraw(now);
        drive.redraw(now);
        void backend.tempsRelease().catch(() => {});
      }
    },
  };
}
