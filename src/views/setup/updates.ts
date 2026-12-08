// Bereich „Updates“ – nur suchen und anzeigen, nie herunterladen oder installieren.
// [Nach Updates suchen] (nur auf Klick) · [Windows Update öffnen] · [Updateverlauf öffnen].
// Während der Suche läuft nur die Zeitanzeige (ein setTimeout-Takt, nur solange die Seite sichtbar ist);
// ein Prozentwert wird nie erfunden.
import { backend, errorText } from "../../api";
import { searchElapsed, sortUpdates, UPDATE_CATEGORY_LABEL, updatesSummary, updateSize } from "../../setuputil";
import type { UpdateItem, UpdateResult } from "../../setuptypes";
import { h, replaceChildren, type Child } from "../../ui/dom";
import { status } from "../../ui/statusbar";
import { badge, noticeBox, table, tbutton } from "../../ui/widgets";
import { rebootNotice } from "./parts";

/** Tabelle der ausstehenden Updates (auch Galerie). */
export function updatesTable(list: UpdateItem[]): HTMLElement {
  return table<UpdateItem>(
    [
      { title: "UPDATE", width: "minmax(0, 3fr)", cell: (u) => h("span", { class: "setup-upd-title", title: u.title }, u.title) },
      { title: "KB", width: "minmax(9ch, 0.6fr)", cell: (u) => (u.kb ? h("code", {}, u.kb) : h("span", { class: "dim" }, "–")) },
      { title: "ART", width: "minmax(9ch, 0.6fr)", cell: (u) => (u.category === "security" ? badge(UPDATE_CATEGORY_LABEL[u.category], "warn") : UPDATE_CATEGORY_LABEL[u.category]) },
      { title: "GRÖSSE", width: "minmax(10ch, 0.6fr)", cell: (u) => updateSize(u.size) },
      { title: "NEUSTART", width: "minmax(8ch, 0.5fr)", cell: (u) => (u.reboot ? "nötig" : h("span", { class: "dim" }, "nein")) },
    ],
    sortUpdates(list),
    "Keine ausstehenden Updates.",
  );
}

/** Zeile „Suche läuft … 12 s [Abbrechen]“ (auch Galerie). */
export function searchingLine(sec: number, onCancel?: () => void): HTMLElement {
  return h("div", { class: "setup-searching" }, h("span", {}, searchElapsed(sec)), onCancel ? tbutton("Abbrechen", { small: true, onclick: onCancel }) : null);
}

export interface UpdatesArea {
  el: HTMLElement;
  activate(): void;
  deactivate(): void;
  setRebootPending(on: boolean): void;
  search(): void;
}

export function createUpdates(): UpdatesArea {
  let active = false;
  let searching = false;
  let started = 0;
  let gen = 0;
  let result: UpdateResult | null = null;
  let err: string | null = null;
  let rebootPending = false;
  const open = (id: string) => () => void backend.checksOpen(id).catch((e) => status(errorText(e), "error"));
  const searchBtn = tbutton("Nach Updates suchen", { primary: true, onclick: () => search() });
  const buttons = h(
    "div",
    { class: "row-actions" },
    searchBtn,
    tbutton("Windows Update öffnen", { onclick: open("windowsupdate"), title: "Installieren übernimmt Windows Update" }),
    tbutton("Updateverlauf öffnen", { onclick: open("updatehistory") }),
  );
  const body = h("div", { class: "stack setup-updates" });
  const el = h("div", { class: "setup-area" }, body);

  function tick(g: number): void {
    if (g !== gen || !active || !searching) return;
    render();
    setTimeout(() => tick(g), 1000);
  }

  function search(): void {
    if (searching) return;
    searching = true;
    err = null;
    started = Date.now();
    const g = ++gen;
    render();
    setTimeout(() => tick(g), 1000);
    backend
      .setupUpdatesSearch()
      .then((r) => {
        result = r;
        rebootPending = r.rebootPending || rebootPending;
        status(r.cancelled ? "Suche abgebrochen" : updatesSummary(r.updates), "info", "setup");
      })
      .catch((e) => {
        err = errorText(e);
        result = null;
      })
      .finally(() => {
        searching = false;
        render();
      });
  }

  function render(): void {
    searchBtn.disabled = searching;
    const parts: Child[] = [
      h("p", { class: "dim" }, "Sys-Conf sucht nur und zeigt, was ansteht. Herunterladen und Installieren übernimmt Windows Update. Sys-Conf startet nie neu."),
      buttons,
    ];
    if (rebootPending) parts.unshift(rebootNotice());
    if (searching) parts.push(searchingLine((Date.now() - started) / 1000, () => void backend.setupUpdatesCancel()));
    else if (err) parts.push(noticeBox({ title: "Suche nicht möglich", text: err, icon: "warning" }));
    else if (result?.cancelled) parts.push(h("p", { class: "dim" }, "Suche abgebrochen."));
    else if (result) parts.push(h("div", { class: "setup-upd-sum" }, updatesSummary(result.updates)), result.updates.length ? updatesTable(result.updates) : null);
    replaceChildren(body, ...parts);
  }

  render();
  return {
    el,
    activate() {
      active = true;
      render();
      if (searching) setTimeout(() => tick(gen), 1000);
    },
    deactivate() {
      active = false;
    },
    setRebootPending(on: boolean) {
      rebootPending = on;
      render();
    },
    search,
  };
}
