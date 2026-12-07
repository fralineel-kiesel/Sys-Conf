// Bausteine des Moduls Einrichten – auch in der Galerie (?gallery=1) zu sehen.
//   appRow()      eine App der festen Liste: Häkchen, Hersteller, Windows-Version, Hinweis, Zustand
//   programRow()  ein Programm (kuratiert, aus dem Preset, ungültig, nicht verfügbar)
//   groupHead()   Kopf einer Gruppe im Sheet (Titel + Kopfsatz)
//   resultList()  Ergebnis je Schritt (erledigt / schon erledigt / übersprungen / fehlgeschlagen / Neustart nötig)
//   rebootNotice() „Neustart ausstehend“ – Sys-Conf startet nie neu
import { CUSTOM_PROGRAM, GROUP_HEAD, mergeRows, RESULT_LABEL, resultKind, validProgramId, WIN_LABEL } from "../../setuputil";
import type { AppRow, ProgramInfo, SetupRow, StepKind } from "../../setuptypes";
import { h, type Child } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { badge, checkbox, needsAdmin, noticeBox, statusText } from "../../ui/widgets";

export type AppState = "locked" | "admin" | "refused" | null;

/** Eine App-Zeile. Ein Klick merkt nur vor. */
export function appRow(r: Pick<AppRow, "id" | "label" | "publisher" | "summary" | "win" | "note" | "locked">, checked: boolean, onChange?: (on: boolean) => void, state: AppState = null): HTMLElement {
  const lockedWhy = r.locked ?? (state === "locked" ? "Durch Richtlinie gesperrt." : null);
  const control = checkbox(r.label, checked, (v) => onChange?.(v));
  const disabled = !onChange || !!lockedWhy;
  if (disabled) {
    (control as HTMLButtonElement).disabled = true;
    control.setAttribute("aria-disabled", "true");
  }
  const side: Child[] = [h("span", { class: "dim small" }, WIN_LABEL[r.win])];
  if (checked) side.unshift(badge("vorgemerkt", "plain", "Wird erst mit „Anwenden …“ entfernt"));
  if (lockedWhy) {
    const b = badge("gesperrt", "warn", lockedWhy);
    b.prepend(icon("lock"));
    side.push(h("span", { class: "status", title: lockedWhy }, b));
  }
  if (state === "admin") side.push(needsAdmin());
  if (state === "refused") side.push(h("span", { class: "status" }, statusText("err", "Windows erlaubt es nicht")));
  return h(
    "div",
    { class: `perf-row setup-row${checked ? " pending" : ""}${disabled ? " locked" : ""}`, "data-id": r.id },
    h(
      "div",
      { class: "perf-main" },
      control,
      h("div", { class: "perf-help dim small" }, `${r.summary} · ${r.publisher}`),
      r.note ? h("div", { class: "perf-help warn-text small" }, r.note) : null,
    ),
    h("div", { class: "perf-side" }, ...side),
  );
}

export type ProgramState = "curated" | "preset" | "invalid" | "unavailable";

/** Eine Programm-Zeile. Ein Klick merkt nur vor. */
export function programRow(p: Pick<ProgramInfo, "id" | "name" | "publisher" | "summary">, checked: boolean, onChange?: (on: boolean) => void, state: ProgramState = "curated"): HTMLElement {
  const invalid = state === "invalid" || (state === "preset" && !validProgramId(p.id));
  const control = checkbox(p.name, checked, (v) => onChange?.(v));
  const disabled = !onChange || state === "unavailable";
  if (disabled) {
    (control as HTMLButtonElement).disabled = true;
    control.setAttribute("aria-disabled", "true");
  }
  const side: Child[] = [h("code", { class: "setup-id", title: "winget-ID" }, p.id)];
  if (checked) side.unshift(badge("vorgemerkt", "plain", "Wird erst mit „Anwenden …“ installiert"));
  if (invalid) side.push(badge("ungültige Paket-ID", "danger", "Wird nie ausgeführt"));
  else if (state === "preset") side.push(badge("aus dem Preset", "warn", CUSTOM_PROGRAM));
  if (state === "unavailable") side.push(h("span", { class: "dim small" }, "winget nicht verfügbar"));
  return h(
    "div",
    { class: `perf-row setup-row${checked ? " pending" : ""}${disabled ? " locked" : ""}`, "data-id": p.id },
    h("div", { class: "perf-main" }, control, h("div", { class: "perf-help dim small" }, state === "preset" ? CUSTOM_PROGRAM : `${p.summary} · ${p.publisher}`)),
    h("div", { class: "perf-side" }, ...side),
  );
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
