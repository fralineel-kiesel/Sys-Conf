// Bausteine im Stil von Mac OS X 10.4–10.6 (Aussehen: src/styles.css).
// Die Views bauen ihre Oberfläche nur aus diesen Funktionen – so bleibt der Stil
// an einer Stelle. (Die Namen panel/tbutton/tag … stammen noch aus Net-Conf und
// bleiben, damit die Netz-Ansichten unverändert weiterlaufen.)
//
//   panel()/card()  Karte: weisser Kasten, Titel oben links (optional als Link), Badges oben rechts
//   pageHead()      Seitenkopf aller Module (Icon-Kachel, Titel, Unterzeile, Aktionen)
//   tbutton()       Button (Pille), primary = Standard-Button (Aqua-Blau)
//   texButton()     Toolbar-Button (textured) mit Icon
//   checkbox()      Checkbox  ·  radio() Radio-Gruppe  ·  listRow() Listenzeile (ganze Zeile schaltet)
//   choice()        Segmented Control (Auswahl)  ·  tabs() Reiter als Segmented Control
//   kvRow()         Zeile "Label   Wert"  ·  kvLine() Wertzeile der Karten (eine Zeile, kürzt mit „…“)
//   tag()           Status: Punkt + Wort ("[ONLINE]" → ● ONLINE), Badge oder Text
//   table()         Tabelle mit abwechselnd gefärbten Zeilen
//   progress()      Fortschrittsbalken  ·  bar()/hashBar() kleiner Balken in einer Zeile
//   badge()         kleines Etikett, adminBadge(), dangerBadge(), win11Badge()
//   winOnly11()     Funktion als „Nur Windows 11“ ausgrauen
//   noticeBox()     deutliche Hinweisfläche (Warnfarbe, Icon, Titel, Text, Buttons)
//   clipValue()     langer Wert, mit „…“ gekürzt, voller Wert im Tooltip, Klick kopiert
//   valView()       Wert mit Zustand (Modul Infos): Wert · „nicht verfügbar“ · Badge
//                   „nicht hinterlegt“ · „nur mit Adminrechten“ + Neustart-Angebot
import { breakParts, isShortValue } from "../format";
import { ADMIN_TEXT, EMPTY_TEXT, NA_TEXT, valTip } from "../infoutil";
import type { Val } from "../infotypes";
import { copyText, h, type Child } from "./dom";
import { icon, type IconColor, type IconName } from "./icons";

export interface Panel {
  el: HTMLElement;
  title: HTMLElement;
  right: HTMLElement;
  body: HTMLElement;
}

/**
 * Karte (früher Panel): Titel oben links, `right` (Badges, Buttons) oben rechts.
 * `link`: der Titel selbst führt ins Modul (Übersicht, Etappe 6) – sichtbar beim Darüberfahren,
 * per Tastatur erreichbar (Tab + Enter), `linkTitle` = Tooltip.
 */
export function panel(title: Child, opts: { cls?: string; right?: Child[]; link?: () => void; linkTitle?: string } = {}, ...children: Child[]): Panel {
  const titleEl = opts.link
    ? h("button", { class: "card-title card-title-link", type: "button", onclick: opts.link, title: opts.linkTitle }, title)
    : h("div", { class: "card-title" }, title);
  const right = h("div", { class: "card-right" }, ...(opts.right ?? []));
  const body = h("div", { class: "card-body" }, ...children);
  const el = h("section", { class: `card ${opts.cls ?? ""}` }, h("header", { class: "card-head" }, titleEl, right), body);
  return { el, title: titleEl, right, body };
}

/** Gleiche Funktion unter neuem Namen – für neue Module. */
export const card = panel;

export interface ButtonOptions {
  onclick?: () => void;
  title?: string;
  cls?: string;
  /** Standard-Button (Aqua-Blau): die eine Hauptaktion eines Bereichs */
  primary?: boolean;
  /** kleine Variante (in Tabellenzeilen) */
  small?: boolean;
  icon?: IconName;
}

/** Normaler Button (Pille). */
export function tbutton(label: string, opts: ButtonOptions = {}): HTMLButtonElement {
  const cls = ["btn", opts.primary ? "btn-default" : "", opts.small ? "btn-small" : "", opts.cls ?? ""];
  const b = h("button", { class: cls.filter(Boolean).join(" "), type: "button", title: opts.title, onclick: opts.onclick });
  if (opts.icon) b.append(icon(opts.icon));
  b.append(label);
  return b;
}

/** Toolbar-Button (textured) mit Icon, optional ohne Text. */
export function texButton(label: string, ic: IconName, opts: { onclick?: () => void; title?: string; iconOnly?: boolean } = {}): HTMLButtonElement {
  const b = h(
    "button",
    {
      class: `btn btn-tex${opts.iconOnly ? " icon-only" : ""}`,
      type: "button",
      title: opts.title ?? (opts.iconOnly ? label : undefined),
      "aria-label": opts.iconOnly ? label : undefined,
      onclick: opts.onclick,
    },
    icon(ic),
  );
  if (!opts.iconOnly) b.append(label);
  return b;
}

/** Link-artiger Button, z. B. „Netz-Health prüfen →“. */
export function linkButton(label: string, onclick: () => void, title?: string): HTMLButtonElement {
  return h("button", { class: "link-btn", type: "button", onclick, title }, label);
}

/** Checkbox. Das Kästchen zeichnet CSS anhand von aria-checked. */
export function checkbox(label: string, checked: boolean, onchange: (v: boolean) => void): HTMLButtonElement {
  const el = h("button", { class: "tcheck", type: "button", role: "checkbox" }, h("span", { class: "mark" }), label);
  const set = (v: boolean) => el.setAttribute("aria-checked", String(v));
  set(checked);
  el.addEventListener("click", () => {
    const v = el.getAttribute("aria-checked") !== "true";
    set(v);
    onchange(v);
  });
  return el;
}

/**
 * Die ganze Zeile schaltet das Häkchen (Etappe 6): Klick irgendwo in `row` (ausser auf einen
 * anderen Button/Link/ein Feld) wirkt wie ein Klick auf `control`. Bedient wird per Tastatur
 * weiterhin das Häkchen selbst (Tab + Leertaste) – es bleibt das eine zugängliche Element.
 */
export function wholeRowToggles(row: HTMLElement, control: HTMLElement): void {
  row.classList.add("row-toggle");
  row.addEventListener("click", (e) => {
    const t = e.target as HTMLElement;
    if (t.closest("button, a, input, select, textarea, summary, label") && !control.contains(t)) return;
    if (control.contains(t)) return; // der Klick aufs Häkchen schaltet schon selbst
    if ((control as HTMLButtonElement).disabled) return;
    control.click();
  });
}

/**
 * Listenzeile (Einrichten: Apps, Programme): Häkchen mit Name, darunter eine graue Zeile 11 px
 * (Beschreibung · Hersteller · ID), optional ein Warnhinweis. Rechts kleine Abzeichen.
 * Die ganze Zeile schaltet das Häkchen. `onToggle` fehlt oder `disabled` → gesperrt.
 */
export function listRow(opts: {
  title: string;
  checked: boolean;
  onToggle?: (v: boolean) => void;
  disabled?: boolean;
  /** graue Zeile unter dem Namen */
  desc?: Child[];
  /** gelber/brauner Hinweis, bleibt sichtbar */
  warn?: string | null;
  /** Abzeichen rechts (vorgemerkt, nur Windows 11, gesperrt …) */
  side?: Child[];
  id?: string;
}): HTMLElement {
  const control = checkbox(opts.title, opts.checked, (v) => opts.onToggle?.(v));
  const disabled = !opts.onToggle || !!opts.disabled;
  if (disabled) {
    (control as HTMLButtonElement).disabled = true;
    control.setAttribute("aria-disabled", "true");
  }
  const desc = (opts.desc ?? []).filter((x) => x !== null && x !== undefined && x !== "");
  const row = h(
    "div",
    { class: `lrow${opts.checked ? " pending" : ""}${disabled ? " locked" : ""}`, "data-id": opts.id },
    h(
      "div",
      { class: "lrow-main" },
      h("div", { class: "lrow-head" }, control, ...(opts.side ?? [])),
      desc.length ? h("div", { class: "lrow-desc" }, ...desc.flatMap((d, i) => (i === 0 ? [d] : [h("span", { class: "lrow-sep", "aria-hidden": "true" }, "·"), d]))) : null,
      opts.warn ? h("div", { class: "lrow-warn" }, opts.warn) : null,
    ),
  );
  if (!disabled) wholeRowToggles(row, control);
  return row;
}

/** Radio-Gruppe. */
export function radio<T extends string>(
  options: { value: T; label: string; title?: string }[],
  value: T,
  onchange: (v: T) => void,
): HTMLElement {
  const group = h("span", { class: "tradio", role: "radiogroup" });
  const buttons = options.map((o) => {
    const b = h("button", { class: "tcheck", type: "button", role: "radio", title: o.title }, h("span", { class: "mark" }), o.label);
    b.addEventListener("click", () => {
      select(o.value);
      onchange(o.value);
    });
    return { b, value: o.value };
  });
  const select = (v: T) => {
    for (const x of buttons) x.b.setAttribute("aria-checked", String(x.value === v));
  };
  select(value);
  group.append(...buttons.map((x) => x.b));
  return group;
}

/** Segmented Control als Auswahl (z. B. Ping-Anzahl 2 · 4 · 8 · 16 · 32 · ∞). */
export function choice<T extends string | number>(
  options: { value: T; label: string; title?: string }[],
  value: T,
  onchange: (v: T) => void,
  opts: { small?: boolean } = {},
): { el: HTMLElement; set(v: T): void } {
  const el = h("span", { class: `seg${opts.small ? " seg-small" : ""}`, role: "radiogroup" });
  const buttons = options.map((o) => {
    const b = h("button", { class: "seg-item", type: "button", role: "radio", title: o.title }, o.label);
    b.addEventListener("click", () => {
      set(o.value);
      onchange(o.value);
    });
    return { b, value: o.value };
  });
  const set = (v: T) => {
    for (const x of buttons) {
      x.b.classList.toggle("on", x.value === v);
      x.b.setAttribute("aria-checked", String(x.value === v));
    }
  };
  set(value);
  el.append(...buttons.map((x) => x.b));
  return { el, set };
}

/** Reiter als Segmented Control, mittig über dem Inhalt. */
export function tabs<T extends string>(
  items: { value: T; label: string; title?: string }[],
  value: T,
  onchange: (v: T) => void,
  opts: { small?: boolean } = {},
): { el: HTMLElement; set(v: T): void } {
  const seg = h("div", { class: `seg${opts.small ? " seg-small" : ""}`, role: "tablist" });
  const el = h("div", { class: "seg-tabs" }, seg);
  const buttons = items.map((it) => {
    const b = h("button", { class: "seg-item", type: "button", role: "tab", title: it.title }, it.label);
    b.addEventListener("click", () => {
      set(it.value);
      onchange(it.value);
    });
    seg.append(b);
    return { b, it };
  });
  const set = (v: T) => {
    for (const { b, it } of buttons) {
      const active = it.value === v;
      b.classList.toggle("on", active);
      b.setAttribute("aria-selected", String(active));
    }
  };
  set(value);
  return { el, set };
}

/**
 * Wertzeile der Karten (Etappe 6): Label links, Wert rechtsbündig in EINER Zeile. Ist der Wert zu
 * lang, wird er mit „…“ gekürzt (nie umgebrochen, nie über den Kartenrand); voller Text im Tooltip.
 * `big` = grosser Wert (22 px) wie „52 °C“ in der Vorlage.
 */
export function kvLine(label: string, value: Child, opts: { title?: string; big?: boolean; cls?: string } = {}): HTMLElement {
  const v = h("span", { class: `kv-line-value${opts.big ? " big-value" : ""}` }, value);
  const tip = opts.title ?? (typeof value === "string" ? value : value instanceof HTMLElement ? value.title || value.textContent || "" : "");
  if (tip) v.title = tip;
  return h("div", { class: `kv-line${opts.cls ? ` ${opts.cls}` : ""}` }, h("span", { class: "kv-line-label", title: label }, label), v);
}

/** Zeile "Label   Wert". Mehrere Werte stehen untereinander. */
export function kvRow(label: string, ...values: Child[]): HTMLElement {
  return h(
    "div",
    { class: "kv-row" },
    h("span", { class: "kv-label", title: label }, label),
    // Texte einzeln einpacken: Zwei Strings direkt nebeneinander würden in der Flex-Spalte
    // sonst zu EINER Zeile verschmelzen („F5 neu ladenIm Modul Netz“).
    h("span", { class: "kv-values" }, ...values.map((v) => (typeof v === "string" ? h("span", {}, v) : v))),
  );
}

/** Pseudo-Befehle aus Net-Conf ("sysconf wlan", "porttest", "ipcalc") – dafür gibt es keinen
 *  Windows-Befehl, darum wird die Zeile dann ausgeblendet statt etwas Falsches zu zeigen. */
const NO_WINDOWS_COMMAND = /^(sysconf|porttest|ipcalc)\b/;

/** Der entsprechende Windows-Befehl (z. B. „ping -n 4 1.1.1.1“) – klein über dem Inhalt. */
export function prompt(cmd: string): { el: HTMLElement; set(cmd: string): void } {
  const text = h("code", {});
  const el = h("div", { class: "cmd-head", title: "Entsprechender Windows-Befehl" }, icon("terminal"), text);
  const set = (c: string) => {
    text.textContent = c;
    el.hidden = !c.trim() || NO_WINDOWS_COMMAND.test(c.trim());
  };
  set(cmd);
  return { el, set };
}

export type TagKind = "ok" | "err" | "warn" | "dim" | "plain";

/** Status-Punkt (grün/gelb/rot/grau). */
export function statusDot(kind: "ok" | "warn" | "err" | "off"): HTMLSpanElement {
  return h("span", { class: `dot dot-${kind}`, "aria-hidden": "true" });
}

/** Punkt + Wort, z. B. ● Verbunden */
export function statusText(kind: "ok" | "warn" | "err" | "off", text: string): HTMLSpanElement {
  const cls = kind === "off" ? "tag-dim" : `tag-${kind}`;
  return h("span", { class: `status ${cls}` }, statusDot(kind), text);
}

/** Kleines Etikett. */
export function badge(text: string, kind: "plain" | "admin" | "win11" | "danger" | "warn" = "plain", title?: string): HTMLSpanElement {
  return h("span", { class: `badge${kind === "plain" ? "" : ` badge-${kind}`}`, title }, text);
}

/** Badge „Admin“: Funktion braucht Administratorrechte. */
export function adminBadge(): HTMLSpanElement {
  const b = badge("Admin", "admin", "Braucht Administratorrechte");
  b.prepend(icon("shield"));
  return b;
}

/** Badge „!“: unterbricht oder ändert das Netz (mit Bestätigung). */
export function dangerBadge(): HTMLSpanElement {
  return badge("!", "danger", "Unterbricht oder ändert die Verbindung – mit Bestätigung");
}

/** Badge „Nur Windows 11“. */
export function win11Badge(): HTMLSpanElement {
  return badge("Nur Windows 11", "win11", "Diese Funktion gibt es erst ab Windows 11");
}

/**
 * Funktion nur unter Windows 11 anbieten: Unter Windows 10 wird `el` ausgegraut
 * (nicht klickbar) und bekommt das Badge „Nur Windows 11“. Für spätere Etappen.
 */
export function winOnly11(el: HTMLElement, isWin11: boolean): HTMLElement {
  const wrap = h("span", { class: `win11-wrap${isWin11 ? "" : " off"}` }, el);
  if (!isWin11) {
    wrap.append(win11Badge());
    if (el instanceof HTMLButtonElement || el instanceof HTMLInputElement || el instanceof HTMLSelectElement) el.disabled = true;
    el.setAttribute("aria-disabled", "true");
  }
  return wrap;
}

/**
 * Status anzeigen. Aus Net-Conf kommen Texte in eckigen Klammern ("[ONLINE]"):
 * * ok/err/warn/dim mit Klammern → Punkt + Wort ("● ONLINE")
 * * plain mit Klammern → neutrales Badge, "[ADMIN]" → Admin-Badge, "[!]" → rotes „!“
 * * ohne Klammern → nur farbiger Text
 * Text nach der Klammer bleibt normaler Text: "[GESPERRT] grund" → ● GESPERRT grund
 */
export function tag(text: string, kind: TagKind = "plain"): HTMLSpanElement {
  const m = /^\[([^\]]*)\]\s*(.*)$/s.exec(text.trim());
  if (!m) return h("span", { class: `tag-${kind}` }, text);
  // "ONLINE" → "Online" (Mac-Stil); Abkürzungen wie "DHCP", "UP", "WLAN" bleiben gross
  const label = niceTitle(m[1].trim());
  const rest = m[2];
  let el: HTMLSpanElement;
  if (label === "!") el = dangerBadge();
  else if (label === "ADMIN") el = adminBadge();
  else if (kind === "plain") el = badge(label || "?");
  else el = statusText(kind === "dim" ? "off" : kind, label || "?");
  if (!rest) return el;
  return h("span", { class: "status" }, el, h("span", { class: `tag-${kind === "plain" ? "plain" : kind}` }, rest));
}

export interface Column<R> {
  title: string;
  /** Breite als CSS-Grid-Wert, z. B. "18ch" oder "minmax(0, 1fr)" */
  width: string;
  cell: (row: R) => Child;
  align?: "right";
  /** Klick auf den Spaltenkopf sortiert */
  onSort?: () => void;
  /** Diese Spalte ist gerade die Sortierung: Pfeil ▲/▼ hinter dem Titel */
  sorted?: "asc" | "desc";
}

/** Kopfzelle: Text oder (sortierbar) Button "Titel ▲" */
function headCell<R>(c: Column<R>): Child {
  if (!c.onSort) return c.title;
  const arrow = c.sorted === "asc" ? " ▲" : c.sorted === "desc" ? " ▼" : "";
  return h(
    "button",
    {
      class: `thsort${c.sorted ? " active" : ""}`,
      type: "button",
      title: "Klicken zum Sortieren",
      "aria-sort": c.sorted === "asc" ? "ascending" : c.sorted === "desc" ? "descending" : "none",
      onclick: c.onSort,
    },
    c.title + arrow,
  );
}

/** Tabelle mit Kopfzeile und abwechselnd gefärbten Zeilen. */
export function table<R>(columns: Column<R>[], rows: R[], emptyText = "keine Einträge"): HTMLElement {
  const template = columns.map((c) => c.width).join(" ");
  const line = (cells: Child[], cls: string) => {
    const row = h("div", { class: cls, role: "row" });
    row.style.gridTemplateColumns = template; // CSSOM – mit der CSP erlaubt
    cells.forEach((cell, i) => row.append(h("span", { class: columns[i].align === "right" ? "cell right" : "cell" }, cell)));
    return row;
  };
  const el = h("div", { class: "ttable", role: "table" });
  // Titel wie im Finder: erster Buchstabe gross, Rest klein ("PROZESS" → "Prozess")
  el.append(line(columns.map((c) => headCell({ ...c, title: niceTitle(c.title) })), "trow thead"));
  if (rows.length === 0) el.append(h("div", { class: "tempty" }, emptyText));
  for (const r of rows) el.append(line(columns.map((c) => c.cell(r)), "trow"));
  return el;
}

/** "PROZESS" → "Prozess", Abkürzungen wie "IP", "MAC", "PID", "DNS" bleiben gross. */
export function niceTitle(t: string): string {
  if (t !== t.toUpperCase()) return t;
  return t
    .split(/(\s+|\/|-)/)
    .map((w) => (w.length <= 4 && /^[A-Z0-9]+$/.test(w) ? w : w.charAt(0) + w.slice(1).toLowerCase()))
    .join("");
}

/**
 * Klickbarer Wert: kopiert sich selbst, Rückmeldung in der Statusleiste.
 * Kurze Werte (IPv4, MAC, Seriennummer …) brechen nie um (Klasse `nowrap`), lange
 * (IPv6, Pfade) nur an sinnvollen Stellen (<wbr> nach „:“, „\“, „/“, „.“).
 */
export function copyable(value: string, text: string = value, opts: { breakable?: boolean } = {}): HTMLElement {
  // breakable: darf auch als kurzer Wert nach „.“, „:“ … umbrechen (Versionsnummern in Tabellen)
  const parts = breakParts(text, opts.breakable);
  const content: Child[] = parts.flatMap((part, i) => (i === 0 ? [part] : [h("wbr", {}), part]));
  return h(
    "button",
    {
      class: isShortValue(text) && !opts.breakable ? "value nowrap" : "value",
      type: "button",
      title: "Klicken zum Kopieren",
      onclick: async () => {
        // dynamischer Import vermeidet eine Import-Schleife widgets ↔ statusbar
        const { status } = await import("./statusbar");
        if (await copyText(value)) status(`kopiert: ${value}`, "ok");
        else status("Kopieren fehlgeschlagen", "error");
      },
    },
    // innerer Span: so gilt die ERSTE Textzeile als Grundlinie (Label daneben bleibt oben)
    h("span", {}, ...content),
  );
}

/**
 * Wert, der bei Platzmangel mit „…“ gekürzt wird (Etappe 6): nie umbrechen, nie etwas daneben
 * überdecken. Der volle Wert steht im Tooltip. `copy` (Standard) = Klick kopiert den vollen Wert,
 * Rückmeldung in der Statusleiste. Für Seriennummern, Modelle, Pfade in Tabellen und Karten.
 */
export function clipValue(value: string, opts: { copy?: boolean; title?: string; cls?: string } = {}): HTMLElement {
  const tip = opts.title ?? value;
  if (opts.copy === false) return h("span", { class: `clipv${opts.cls ? ` ${opts.cls}` : ""}`, title: tip }, value);
  return h(
    "button",
    {
      class: `value clipv${opts.cls ? ` ${opts.cls}` : ""}`,
      type: "button",
      title: `${tip}\nKlicken zum Kopieren`,
      onclick: async () => {
        const { status } = await import("./statusbar");
        if (await copyText(value)) status(`kopiert: ${value}`, "ok");
        else status("Kopieren fehlgeschlagen", "error");
      },
    },
    h("span", {}, value),
  );
}

/** Fortschrittsbalken (Aqua) für einen Wert 0..1. */
export function progress(fraction: number, opts: { kind?: "warn" | "err"; inline?: boolean; label?: string } = {}): HTMLElement {
  const f = Math.max(0, Math.min(1, Number.isFinite(fraction) ? fraction : 0));
  const fill = h("span", { class: "progress-fill" });
  fill.style.width = `${Math.round(f * 100)}%`; // CSSOM – mit der CSP erlaubt
  const cls = ["progress", opts.kind ?? "", opts.inline ? "inline" : ""].filter(Boolean).join(" ");
  return h(
    "span",
    { class: cls, role: "progressbar", "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": String(Math.round(f * 100)), "aria-label": opts.label },
    fill,
  );
}

/** Kleiner Balken in einer Textzeile (z. B. WLAN-Signal). `width` = Breite in Zeichen. */
export function bar(fraction: number, width = 10): HTMLElement {
  const p = progress(fraction, { inline: true });
  p.style.width = `${width * 0.6}rem`;
  return p;
}

/** Wie bar() – früher der Textbalken [#####-----] (Signal, Kanal-Belegung). */
export function hashBar(fraction: number, width = 10): HTMLElement {
  return bar(fraction, width);
}

/**
 * Kopf einer Seite – EIN Baustein für alle Module (Etappe 6): Icon-Kachel 46 px, Titel 17 px fett,
 * eine Unterzeile 11 px grau, Aktionen rechts (brechen bei schmalem Fenster geordnet um).
 */
export function pageHead(ic: IconName, title: Child, sub: Child[] = [], right: Child[] = [], color?: IconColor): HTMLElement {
  return h(
    "header",
    { class: "page-head" },
    h("div", { class: "page-icon" }, icon(ic, color ?? "dark")),
    h("div", { class: "page-head-text" }, h("div", { class: "page-title" }, title), h("div", { class: "page-sub" }, ...sub)),
    right.length ? h("div", { class: "page-actions" }, ...right) : null,
  );
}

/** Suchfeld (rund, mit Lupe). */
export function searchField(placeholder: string, label = "Suchen"): { el: HTMLElement; input: HTMLInputElement } {
  const input = h("input", { type: "text", placeholder, spellcheck: "false", autocomplete: "off", "aria-label": label });
  const el = h("label", { class: "search" }, icon("search"), input);
  return { el, input };
}

/** „nicht verfügbar“ (gedimmt), Grund im Tooltip. */
export function unavailable(why?: string): HTMLElement {
  return h("span", { class: "dim val-na", title: why || undefined }, NA_TEXT);
}

/** Badge „nicht hinterlegt“: Der Hersteller hat einen Platzhalter eingetragen. */
export function notSetBadge(raw?: string): HTMLElement {
  return badge(EMPTY_TEXT, "plain", valTip({ s: "empty", raw: raw ?? "" }));
}

/**
 * Deutliche Hinweisfläche in der Warnfarbe der App: Icon, fetter Titel, ein, zwei Sätze,
 * darunter Buttons. Für Dinge, die man nicht übersehen soll (z. B. „Für die CPU-Temperatur
 * fehlen Adminrechte“). Status steht als Text im Titel – nie nur über die Farbe.
 */
export function noticeBox(opts: { title: string; text: Child; icon?: IconName; actions?: Child[]; kind?: "warn" | "info" }): HTMLElement {
  const kind = opts.kind ?? "warn";
  return h(
    "div",
    { class: `notice notice-${kind}`, role: "note" },
    h("div", { class: `notice-icon ${kind === "warn" ? "warn-text" : "ic-blue"}` }, icon(opts.icon ?? "shield")),
    h(
      "div",
      { class: "notice-main" },
      h("div", { class: "notice-title" }, opts.title),
      h("div", { class: "notice-text" }, opts.text),
      opts.actions?.length ? h("div", { class: "panel-actions notice-actions" }, ...opts.actions) : null,
    ),
  );
}

/** „nur mit Adminrechten“ + Link „Als Administrator neu starten“. */
export function needsAdmin(): HTMLElement {
  const restart = linkButton("Als Administrator neu starten", () => {
    // dynamischer Import vermeidet eine Import-Schleife widgets ↔ admin/modal
    void import("./admin").then((m) => m.askRestartAsAdmin("Dieser Wert lässt sich nur mit Administratorrechten auslesen."));
  });
  return h("span", { class: "status val-admin" }, adminBadge(), h("span", { class: "dim" }, ADMIN_TEXT), restart);
}

/**
 * Wert mit Zustand anzeigen (Modul Infos). `copy` = Klick kopiert den Wert (Standard),
 * `fmt` formatiert ihn. Fehlende Werte nie leer: „nicht verfügbar“ usw.
 */
export function valView<T>(
  v: Val<T> | null | undefined,
  opts: { fmt?: (x: T) => string; copy?: boolean; cls?: string; breakable?: boolean; clip?: boolean } = {},
): HTMLElement {
  if (!v || v.s === "na") return unavailable(v?.why);
  if (v.s === "empty") return notSetBadge(v.raw);
  if (v.s === "admin") return needsAdmin();
  const text = opts.fmt ? opts.fmt(v.v) : String(v.v);
  if (!text.trim()) return unavailable();
  // clip: in Tabellen und Karten mit „…“ kürzen statt umbrechen (voller Wert im Tooltip)
  if (opts.clip) return clipValue(text, { copy: opts.copy, cls: opts.cls });
  const el = opts.copy === false ? h("span", {}, text) : copyable(text, text, { breakable: opts.breakable });
  if (opts.cls) el.classList.add(...opts.cls.split(" "));
  return el;
}
