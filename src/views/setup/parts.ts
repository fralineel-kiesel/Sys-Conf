// Bausteine des Moduls Einrichten – auch in der Galerie (?gallery=1) zu sehen.
//   appRow()      eine App der festen Liste: kompakte Listenzeile (Häkchen, Beschreibung, Hersteller
//                 nur wenn nicht Microsoft, Abzeichen nur bei Einschränkung, Hinweis, Zustand)
//   programRow()  ein Programm (kuratiert, aus dem Preset, ungültig, nicht verfügbar), winget-ID grau
//   groupHead()   Kopf einer Gruppe im Sheet (Titel + Kopfsatz)
//   resultList()  Ergebnis je Schritt (erledigt / schon erledigt / übersprungen / fehlgeschlagen / Neustart nötig)
//   rebootNotice() „Neustart ausstehend“ – Sys-Conf startet nie neu
import { CUSTOM_PROGRAM, GROUP_HEAD, mergeRows, publisherShown, RESULT_LABEL, resultKind, validProgramId, winOnlyLabel } from "../../setuputil";
import type { AppRow, ProgramInfo, SetupRow, StepKind } from "../../setuptypes";
import { h, type Child } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { badge, listRow, needsAdmin, noticeBox, statusText } from "../../ui/widgets";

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

/** Eine Programm-Zeile (kompakte Listenzeile). winget-ID klein und grau in der zweiten Zeile. */
export function programRow(
  p: Pick<ProgramInfo, "id" | "name" | "publisher" | "summary"> & { note?: string | null },
  checked: boolean,
  onChange?: (on: boolean) => void,
  state: ProgramState = "curated",
): HTMLElement {
  const invalid = state === "invalid" || (state === "preset" && !validProgramId(p.id));
  const side: Child[] = [];
  if (checked) side.push(badge("vorgemerkt", "plain", "Wird erst mit „Anwenden …“ installiert"));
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
export function resultList(rows: SetupRow[]): HTMLElement {
  return h(
    "ul",
    { class: "perf-result setup-result" },
    ...mergeRows(rows).map((x) => {
      const detail = x.result === "done" && x.kind === "einstellung" && x.fromText ? `${x.fromText} → ${x.toText}` : x.reason;
      const out = x.output ? h("details", { class: "setup-output" }, h("summary", { class: "small" }, "Ausgabe von winget"), h("pre", {}, x.output)) : null;
      return h("li", {}, statusText(resultKind(x.result), RESULT_LABEL[x.result]), h("span", { class: "perf-result-label" }, x.label), h("span", { class: "dim small" }, detail), out);
    }),
  );
}

/** Ausstehender Neustart – gut sichtbar, aber Sys-Conf startet nie neu. */
export function rebootNotice(): HTMLElement {
  return noticeBox({ title: "Neustart ausstehend", text: "Windows wartet auf einen Neustart (z. B. nach Updates). Sys-Conf startet nie selbst neu – starte den PC neu, wenn es dir passt.", icon: "refresh" });
}
