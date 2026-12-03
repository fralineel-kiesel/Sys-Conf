// Eine Temperatur-Zeile der Seite Temps: grosse Zahl + Status (Punkt UND Wort), Sparkline
// der letzten 60 s, Min/Max seit dem Öffnen. Die Sparkline ist ein kleines SVG ohne
// Bibliothek; die Farbe kommt aus styles.css (--graph-bar).
import { fmtTemp, HISTORY_MS, levelKind, levelLabel, limitsText, sparkPath, type History } from "../../tempsutil";
import type { TempReading } from "../../temptypes";
import type { Val } from "../../infotypes";
import { h } from "../../ui/dom";
import { statusText } from "../../ui/widgets";

const SVG = "http://www.w3.org/2000/svg";
/** Zeichenfläche der Sparkline (viewBox); die Grösse auf dem Bildschirm setzt CSS. */
const SPARK_W = 160;
const SPARK_H = 32;

export interface SensorView {
  el: HTMLElement;
  /** Neuer Messwert (oder „nicht verfügbar“). */
  update(v: Val<TempReading>, now: number): void;
  /** Wert ohne Einordnung (ACPI-Zonen: keine Schwellen von Sys-Conf) */
  updateRaw(c: number, now: number): void;
  /** Nur neu zeichnen (z. B. nach Pause), ohne Messpunkt */
  redraw(now: number): void;
}

/** Sparkline als SVG (auch für die Galerie). */
export function sparkline(): { el: SVGSVGElement; draw(d: string): void } {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", `0 0 ${SPARK_W} ${SPARK_H}`);
  svg.setAttribute("preserveAspectRatio", "none");
  svg.setAttribute("class", "spark");
  svg.setAttribute("aria-hidden", "true");
  const base = document.createElementNS(SVG, "line");
  base.setAttribute("class", "spark-base");
  base.setAttribute("x1", "0");
  base.setAttribute("x2", String(SPARK_W));
  base.setAttribute("y1", String(SPARK_H - 0.5));
  base.setAttribute("y2", String(SPARK_H - 0.5));
  base.setAttribute("vector-effect", "non-scaling-stroke");
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("class", "spark-line");
  path.setAttribute("vector-effect", "non-scaling-stroke");
  svg.append(base, path);
  return { el: svg, draw: (d) => path.setAttribute("d", d) };
}

/** `neutral` = ohne Bewertung (kein Grün/Gelb/Rot), z. B. ACPI-Zonen. */
export function sensorView(label: string, history: History, sub?: string, neutral = false): SensorView {
  const big = h("span", { class: "temp-big" }, "–");
  const state = h("span", { class: "temp-state" });
  const spark = sparkline();
  const minmax = h("span", { class: "temp-minmax dim" });
  const el = h(
    "div",
    { class: `temp-row${neutral ? " neutral" : ""}` },
    h("div", { class: "temp-label" }, h("div", {}, label), sub ? h("div", { class: "dim small" }, sub) : null),
    h("div", { class: "temp-now" }, big, state),
    h("div", { class: "temp-spark", title: "Verlauf der letzten 60 Sekunden" }, spark.el),
    minmax,
  );

  const redraw = (now: number) => {
    spark.draw(sparkPath(history.samples(now), now, SPARK_W, SPARK_H, HISTORY_MS));
    minmax.textContent = history.min !== null && history.max !== null ? `Min ${fmtTemp(history.min)} · Max ${fmtTemp(history.max)}` : "Min – · Max –";
    minmax.title = "Seit dem Öffnen der Seite";
  };

  return {
    el,
    update(v, now) {
      history.add(now, v.s === "ok" ? v.v.value : null);
      if (v.s === "ok") {
        big.textContent = fmtTemp(v.v.value);
        const kind = levelKind(v.v.level);
        state.replaceChildren(statusText(kind, levelLabel(v.v.level)));
        state.title = limitsText(v.v.limits);
        big.className = `temp-big tag-${kind === "ok" ? "plain" : kind}`;
      } else {
        big.textContent = "–";
        big.className = "temp-big dim";
        const why = v.s === "na" ? v.why : v.s === "admin" ? "nur mit Adminrechten" : "";
        state.replaceChildren(h("span", { class: "dim", title: why }, "nicht verfügbar"));
        state.title = why;
      }
      redraw(now);
    },
    updateRaw(c, now) {
      history.add(now, c);
      big.textContent = fmtTemp(c);
      big.className = "temp-big";
      state.replaceChildren(h("span", { class: "dim" }, "ohne Bewertung"));
      state.title = "Für ACPI-Zonen gibt es keine verlässlichen Schwellen – Sys-Conf bewertet sie darum nicht.";
      redraw(now);
    },
    redraw,
  };
}
