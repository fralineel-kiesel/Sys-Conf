// Platzhalter-Seite für Module, die erst in einer späteren Etappe kommen:
// Icon, Name, ein Satz dazu, was kommt, und „Kommt in Etappe X“.
import type { ModuleDef } from "../modules";
import { h } from "../ui/dom";
import { icon } from "../ui/icons";
import { badge } from "../ui/widgets";

export function createPlaceholder(m: ModuleDef): HTMLElement {
  return h(
    "section",
    { class: "view", "data-view": m.id },
    h(
      "div",
      { class: "placeholder" },
      h("div", { class: "page-icon" }, icon(m.icon, m.color)),
      h("div", { class: "page-title" }, m.label),
      h("p", { class: "dim" }, m.summary),
      badge(`Kommt in Etappe ${m.stage}`),
    ),
  );
}
