// Bausteine des Moduls Leistung – auch in der Galerie (?gallery=1) zu sehen.
//   settingRow()   eine Einstellung: Ist-Zustand, Schalter/Auswahl, vorgemerkt, gesperrt …
//   modeBody()     Modus-Auswahl (Segmented Control) mit „Aktuell: …“ und Erklärung
//   pendingBar()   Leiste „3 Änderungen vorgemerkt“ [Verwerfen] [Anwenden …]
//   driftNotice()  Hinweis „Seit der letzten Änderung wurde etwas anders eingestellt“
import { MODE_LABEL, sameValue, valueLabel, type PerfRow } from "../../perfutil";
import type { Drift, ModeId, ModeInfo, PerfValue } from "../../perftypes";
import { h, type Child } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { badge, checkbox, choice, needsAdmin, noticeBox, tbutton, unavailable, wholeRowToggles, win11Badge } from "../../ui/widgets";

export interface RowOptions {
  /** vorgemerkter Wert (undefined = nichts vorgemerkt) */
  pending?: PerfValue;
  onChange?: (v: PerfValue) => void;
}

/** Zustand rechts: gesperrt / nur mit Adminrechten / nicht vorhanden … */
function availView(r: PerfRow): Child {
  switch (r.avail) {
    case "admin":
      return needsAdmin();
    case "policy": {
      const b = badge("gesperrt", "warn", r.why);
      b.prepend(icon("lock"));
      return h("span", { class: "status", title: r.why }, b, h("span", { class: "dim" }, "Durch Richtlinie festgelegt"));
    }
    case "missing":
      return r.win11Only ? win11Badge() : unavailable(r.why);
    case "unreadable":
      return unavailable(r.why);
    case "readonly":
      return h("span", { class: "dim small", title: r.why }, "nur Anzeige");
    default:
      return null;
  }
}

/** Eine Einstellungs-Zeile. Ein Klick merkt nur vor – geschrieben wird erst mit „Anwenden …“. */
export function settingRow(r: PerfRow, opts: RowOptions = {}): HTMLElement {
  const changeable = r.avail === "ok";
  const pending = opts.pending;
  const shown = pending ?? r.value;
  const side: Child[] = [];
  let control: HTMLElement;

  if (r.kind === "toggle" || r.kind === "info") {
    const checked = shown?.k === "bool" ? shown.v : false;
    control = checkbox(r.label, checked, (v) => opts.onChange?.({ k: "bool", v }));
    control.title = r.help;
    if (!changeable || !opts.onChange) {
      (control as HTMLButtonElement).disabled = true;
      control.setAttribute("aria-disabled", "true");
    }
    if (r.mixed && pending === undefined) side.push(h("span", { class: "dim small" }, "uneinheitlich"));
    else if (r.unset && pending === undefined) side.push(h("span", { class: "dim small", title: "Der Wert ist nicht gesetzt – Windows verwendet seinen Standard." }, "nicht gesetzt (Windows-Standard)"));
  } else {
    // Auswahl (Energiemodus, Plan, Zeitlimit)
    const sel = h("select", { class: "tselect", "aria-label": r.label }) as HTMLSelectElement;
    if (!shown) sel.append(h("option", { value: "-1", selected: true, disabled: true }, "nicht lesbar"));
    r.options.forEach((o, i) => {
      const opt = h("option", { value: String(i) }, o.label) as HTMLOptionElement;
      if (sameValue(o.value, shown)) opt.selected = true;
      sel.append(opt);
    });
    sel.disabled = !changeable || !opts.onChange;
    sel.addEventListener("change", () => {
      const o = r.options[Number(sel.value)];
      if (o) opts.onChange?.(o.value);
    });
    control = h("span", { class: "perf-label", title: r.help }, r.label);
    side.push(h("span", { class: "select-wrap" }, sel));
  }

  if (pending !== undefined) {
    side.unshift(h("span", { class: "status" }, badge("vorgemerkt", "plain", "Wird erst mit „Anwenden …“ geändert"), h("span", { class: "dim small" }, `jetzt: ${r.mixed ? "uneinheitlich" : valueLabel({ group: r.group, options: r.options }, r.value)}`)));
  }
  const state = availView(r);
  if (state) side.push(state);

  const help = r.kind === "toggle" || r.kind === "info" ? h("div", { class: "perf-help dim small" }, r.help) : null;
  const row = h(
    "div",
    { class: `perf-row${pending !== undefined ? " pending" : ""}${changeable ? "" : " locked"}`, "data-id": r.key },
    h("div", { class: "perf-main" }, control, help),
    h("div", { class: "perf-side" }, ...side),
  );
  // Schalter: die ganze Zeile schaltet das Häkchen (merkt nur vor, wie das Häkchen selbst)
  if (r.kind === "toggle" && changeable && opts.onChange) wholeRowToggles(row, control);
  return row;
}

/** Modus-Auswahl: ein Klick merkt nur vor. */
export function modeBody(modes: ModeInfo[], current: ModeId | null, pendingMode: ModeId | null, onPick: (m: ModeId) => void): HTMLElement {
  const selected = pendingMode ?? current;
  const seg = choice<ModeId | "">(
    modes.map((m) => ({ value: m.id, label: m.label, title: m.summary })),
    selected ?? "",
    (v) => v && onPick(v),
  );
  const shown = modes.find((m) => m.id === selected);
  const now = h("div", { class: "perf-mode-now" }, h("span", { class: "dim" }, "Aktuell:"), h("strong", {}, current ? MODE_LABEL[current] : "Benutzerdefiniert"));
  const lines: Child[] = [];
  if (shown) lines.push(h("p", { class: "perf-mode-sum" }, shown.summary));
  else lines.push(h("p", { class: "perf-mode-sum dim" }, "Die aktuellen Einstellungen passen zu keinem Modus. Ein Klick auf einen Modus merkt dessen Werte vor."));
  if (pendingMode) lines.push(h("div", { class: "small" }, `Modus „${MODE_LABEL[pendingMode]}“ vorgemerkt – noch nichts geändert.`));
  for (const n of shown?.notes ?? []) {
    const battery = n.includes("Akku");
    lines.push(h("div", { class: battery ? "warn-text small" : "dim small" }, n));
  }
  return h("div", { class: "perf-mode" }, h("div", { class: "perf-mode-head" }, seg.el, now), ...lines);
}

/** Leiste unten: erscheint, sobald etwas vorgemerkt ist. */
export function pendingBar(text: string, onDiscard: () => void, onApply: () => void): HTMLElement {
  return h(
    "div",
    { class: "perf-pending", role: "region", "aria-label": "Vorgemerkte Änderungen" },
    icon("sliders"),
    h("span", { class: "perf-pending-text" }, text),
    tbutton("Verwerfen", { onclick: onDiscard, title: "Vorgemerktes vergessen – es wurde noch nichts geändert" }),
    tbutton("Anwenden …", { primary: true, onclick: onApply, title: "Zeigt zuerst, was geändert wird" }),
  );
}

/** Dezenter Hinweis: Seit der letzten Änderung durch Sys-Conf wurde etwas anders eingestellt. Kein Fehler. */
export function driftNotice(drift: Drift[]): HTMLElement {
  const list = h("ul", { class: "perf-drift" }, ...drift.slice(0, 12).map((d) => h("li", {}, h("strong", {}, d.label), `: von Sys-Conf ${d.expected}, jetzt ${d.now}`)));
  if (drift.length > 12) list.append(h("li", { class: "dim" }, `… und ${drift.length - 12} weitere`));
  return noticeBox({
    kind: "info",
    icon: "info",
    title: "Seit der letzten Änderung wurde etwas anders eingestellt",
    text: h("div", {}, h("div", { class: "small" }, "Das ist kein Fehler – z. B. Windows, ein Update, eine Richtlinie oder du selbst. Sys-Conf korrigiert nichts von sich aus."), list),
  });
}
