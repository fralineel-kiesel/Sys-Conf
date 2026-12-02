// Gemeinsame Helfer der Reiter im Modul „Infos“.
import { info, type InfoData, type InfoKind } from "../../infostore";
import { h, replaceChildren } from "../../ui/dom";
import { status } from "../../ui/statusbar";
import { linkButton } from "../../ui/widgets";

/** Erst nach so vielen ms „lädt …“ zeigen – schnelle Abfragen flackern sonst. */
export const LOADING_DELAY_MS = 300;

export interface TabView {
  el: HTMLElement;
  /** Reiter wird gezeigt: Daten laden, falls noch nicht im Speicher */
  open(): void;
  /** „Aktualisieren“ (F5): neu lesen, alte Ansicht bleibt bis dahin stehen */
  refresh(): void;
}

/**
 * Reiter, der genau eine Datenart anzeigt. `render` bekommt die Daten und baut den
 * Inhalt von `body` neu. Lädt erst beim ersten `open()`.
 */
export function lazyTab<K extends InfoKind>(kind: K, render: (data: InfoData[K]) => void, body: HTMLElement): Omit<TabView, "el"> {
  let shown: InfoData[K] | undefined;
  let timer: number | undefined;

  const showData = () => {
    const d = info.get(kind);
    if (d !== undefined && d !== shown) {
      shown = d;
      render(d);
    }
  };

  const load = (force: boolean) => {
    if (!force && info.get(kind) !== undefined) return showData();
    window.clearTimeout(timer);
    // Ladehinweis nur, wenn noch nichts zu sehen ist (beim Aktualisieren bleibt die alte Ansicht)
    if (shown === undefined) {
      timer = window.setTimeout(() => {
        if (shown === undefined) replaceChildren(body, h("p", { class: "loading-note" }, "lädt …"));
      }, LOADING_DELAY_MS);
    }
    info
      .load(kind, force)
      .then(() => {
        window.clearTimeout(timer);
        showData();
        if (force) status("Infos neu gelesen", "ok");
      })
      .catch((err) => {
        window.clearTimeout(timer);
        const msg = String(err);
        if (shown === undefined) {
          replaceChildren(
            body,
            h(
              "p",
              { class: "loading-note" },
              h("span", { class: "tag-err" }, `Die Daten konnten nicht gelesen werden: ${msg} `),
              linkButton("Erneut versuchen", () => load(true)),
            ),
          );
        }
        status(msg, "error");
      });
  };

  return { open: () => load(false), refresh: () => load(true) };
}

/** Karte über die ganze Breite (für Tabellen). */
export function wide(el: HTMLElement): HTMLElement {
  el.classList.add("span-all");
  return el;
}
