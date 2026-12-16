// Bausteine des Moduls Einrichten – auch in der Galerie (?gallery=1) zu sehen.
//   appRow()      eine App der festen Liste: kompakte Listenzeile (Häkchen, Beschreibung, Hersteller
//                 nur wenn nicht Microsoft, Abzeichen nur bei Einschränkung, Hinweis, Zustand)
//   programRow()  ein Programm (kuratiert, aus dem Preset, ungültig, nicht verfügbar), winget-ID grau
//   groupHead()   Kopf einer Gruppe im Sheet (Titel + Kopfsatz)
//   resultList()  Ergebnis je Schritt (erledigt / schon erledigt / übersprungen / fehlgeschlagen / Neustart nötig)
//   rebootNotice() „Neustart ausstehend“ – Sys-Conf startet nie neu
import { CUSTOM_PROGRAM, GROUP_HEAD, USER_SCOPE_TEXT, USER_SCOPE_TITLE, HAND_ELEVATED_NOTE, HAND_INSTALL_INTRO, type HandInstall, mergeRows, publisherShown, RESULT_LABEL, resultKind, validProgramId, winOnlyLabel } from "../../setuputil";
import type { AppRow, LinkOpened, ProgramInfo, SetupRow, StepKind } from "../../setuptypes";
import { copyText, h, replaceChildren, type Child } from "../../ui/dom";
import { status } from "../../ui/statusbar";
import { icon } from "../../ui/icons";
import { badge, clipValue, listRow, needsAdmin, noticeBox, panel, statusText, tbutton } from "../../ui/widgets";

export type AppState = "locked" | "admin" | "refused" | null;

/** Eine App-Zeile (kompakte Listenzeile, die ganze Zeile schaltet). Ein Klick merkt nur vor. */
export function appRow(r: Pick<AppRow, "id" | "label" | "publisher" | "summary" | "win" | "note" | "locked">, checked: boolean, onChange?: (on: boolean) => void, state: AppState = null): HTMLElement {
  const lockedWhy = r.locked ?? (state === "locked" ? "Durch Richtlinie gesperrt." : null);
  const side: Child[] = [];
  if (checked) side.push(badge("vorgemerkt", "plain", "Wird erst mit „Anwenden …“ entfernt"));
  const only = winOnlyLabel(r.win);
  if (only) side.push(badge(only, "win11", `Diese App gibt es ${only.replace("nur ", "nur unter ")}.`));
  if (lockedWhy) {
    const b = badge("gesperrt", "warn", lockedWhy);
    b.prepend(icon("lock"));
    side.push(h("span", { class: "status", title: lockedWhy }, b));
  }
  if (state === "admin") side.push(needsAdmin());
  if (state === "refused") side.push(h("span", { class: "status" }, statusText("err", "Windows erlaubt es nicht")));
  return listRow({
    id: r.id,
    title: r.label,
    checked,
    onToggle: onChange,
    disabled: !!lockedWhy,
    desc: [r.summary.replace(/\.$/, ""), publisherShown(r.publisher)],
    warn: r.note,
    side,
  });
}

export type ProgramState = "curated" | "preset" | "invalid" | "unavailable";

/** Öffnen einer Seite aus der festen Link-Liste (links.rs): Adressen zur Anzeige, Öffnen per ID. */
export interface LinkOpener {
  urls: Map<string, string>;
  onOpen: (id: string) => Promise<LinkOpened | null>;
}

/**
 * Knopf für eine Seite aus links.rs. Wird sie nicht geöffnet (z. B. erhöht ohne Explorer), steht
 * an seiner Stelle die Adresse mit „Kopieren“ – Sys-Conf öffnet nie einen Browser mit Adminrechten.
 */
export function linkOpenButton(id: string, label: string, opener: LinkOpener, title?: string): HTMLElement {
  const b = tbutton(label, { small: true, title: title ?? opener.urls.get(id) ?? "" });
  b.addEventListener("click", () =>
    void opener.onOpen(id).then((r) => {
      if (r && !r.opened) b.replaceWith(linkFallback(id, label, opener) ?? h("span", { class: "dim small" }, "nicht verfügbar"));
    }),
  );
  return b;
}

function linkFallback(id: string, label: string, opener: LinkOpener): HTMLElement | null {
  const url = opener.urls.get(id);
  if (!url) return null;
  const copy = tbutton("Kopieren", {
    small: true,
    title: url,
    onclick: () => void copyText(url).then((ok) => status(ok ? `kopiert: ${url}` : "Kopieren fehlgeschlagen", ok ? "ok" : "error")),
  });
  return h("span", { class: "setup-hand-url" }, h("span", { class: "dim small" }, `${label}: `), clipValue(url), copy);
}

/** Eine Programm-Zeile (kompakte Listenzeile). winget-ID klein und grau in der zweiten Zeile. */
export function programRow(
  p: Pick<ProgramInfo, "id" | "name" | "publisher" | "summary"> & { note?: string | null; link?: string | null; scope?: ProgramInfo["scope"] },
  checked: boolean,
  onChange?: (on: boolean) => void,
  state: ProgramState = "curated",
  opener?: LinkOpener,
): HTMLElement {
  const invalid = state === "invalid" || (state === "preset" && !validProgramId(p.id));
  const side: Child[] = [];
  if (checked) side.push(badge("vorgemerkt", "plain", "Wird erst mit „Anwenden …“ installiert"));
  if (p.scope === "user" && !(p.note ?? "").startsWith(USER_SCOPE_TEXT)) side.push(badge("nur dieses Konto", "plain", USER_SCOPE_TITLE));
  if (p.link && opener) side.push(linkOpenButton(p.link, "Herstellerseite", opener, "Offizielle Seite des Herstellers öffnen (ohne Adminrechte) – falls winget scheitert"));
  if (invalid) side.push(badge("ungültige Paket-ID", "danger", "Wird nie ausgeführt"));
  else if (state === "preset") side.push(badge("aus dem Preset", "warn", CUSTOM_PROGRAM));
  if (state === "unavailable") side.push(h("span", { class: "dim small" }, "winget nicht verfügbar"));
  const id = h("code", { class: "setup-id", title: "winget-ID" }, p.id);
  return listRow({
    id: p.id,
    title: p.name,
    checked,
    onToggle: onChange,
    disabled: state === "unavailable",
    desc: state === "preset" ? [CUSTOM_PROGRAM, id] : [p.summary.replace(/\.$/, ""), publisherShown(p.publisher), id],
    warn: p.note ?? null,
    side,
  });
}

/** Kopf einer Gruppe im Sheet: Titel, Anzahl, Kopfsatz. */
export function groupHead(kind: StepKind, count: number): HTMLElement {
  const g = GROUP_HEAD[kind];
  const irreversible = kind !== "einstellung";
  return h(
    "div",
    { class: `setup-group-head${irreversible ? " irreversible" : ""}` },
    h("div", { class: "setup-group-title" }, irreversible ? icon("warning") : null, `${g.title} (${count})`),
    h("div", { class: irreversible ? "small warn-text" : "small dim" }, g.text),
  );
}

/** Ergebnis je Schritt. Die winget-Ausgabe steht einklappbar darunter – immer als Text. */
export function resultList(rows: SetupRow[], vendor?: { linkFor: (programId: string) => string | null; opener: LinkOpener }): HTMLElement {
  return h(
    "ul",
    { class: "perf-result setup-result" },
    ...mergeRows(rows).map((x) => {
      const detail = x.result === "done" && x.kind === "einstellung" && x.fromText ? `${x.fromText} → ${x.toText}` : x.reason;
      const out = x.output ? h("details", { class: "setup-output" }, h("summary", { class: "small" }, "Ausgabe von winget"), h("pre", {}, x.output)) : null;
      // Browser nicht installiert → direkt der Ausweg über die Herstellerseite (Etappe 7)
      const link = vendor && x.kind === "programmInstallieren" && x.result === "failed" ? vendor.linkFor(x.id) : null;
      const btn = link && vendor ? linkOpenButton(link, "Herstellerseite", vendor.opener) : null;
      return h("li", {}, statusText(resultKind(x.result), RESULT_LABEL[x.result]), h("span", { class: "perf-result-label" }, x.label), h("span", { class: "dim small" }, detail), btn, out);
    }),
  );
}

/** Ausstehender Neustart – gut sichtbar, aber Sys-Conf startet nie neu. */
export function rebootNotice(): HTMLElement {
  return noticeBox({ title: "Neustart ausstehend", text: "Windows wartet auf einen Neustart (z. B. nach Updates). Sys-Conf startet nie selbst neu – starte den PC neu, wenn es dir passt.", icon: "refresh" });
}

/**
 * Abschnitt „Von Hand installieren“ (Etappe 6): Name, zwei kurze Sätze, Knopf. Keine Häkchen –
 * nichts davon lässt sich vormerken oder in ein Preset schreiben. Der Knopf schickt nur die
 * Link-ID; nicht geöffnet (z. B. erhöht ohne Explorer) → Adresse mit „Kopieren“ statt des Knopfs.
 */
export function handInstallCard(items: HandInstall[], opts: { elevated: boolean; urls: Map<string, string>; onOpen: (id: string) => Promise<LinkOpened | null> }): HTMLElement {
  const card = panel("VON HAND INSTALLIEREN", { cls: "setup-hand" });
  const rows = items.map((it) => {
    const actions = h("div", { class: "setup-hand-actions" });
    replaceChildren(actions, ...it.links.map((l) => linkOpenButton(l.id, l.label, opts)));
    return h(
      "div",
      { class: "setup-hand-row", "data-key": it.key },
      h("div", { class: "setup-hand-main" }, h("div", { class: "setup-hand-name" }, it.name), h("div", { class: "dim small" }, it.text)),
      it.links.length ? actions : null,
    );
  });
  replaceChildren(card.body, h("p", { class: "dim small" }, HAND_INSTALL_INTRO), opts.elevated ? h("p", { class: "small warn-text" }, HAND_ELEVATED_NOTE) : null, h("div", { class: "lgrid" }, ...rows));
  return card.el;
}
