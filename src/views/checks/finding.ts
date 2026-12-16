// Eine Zeile im Modul Checks: Status (Punkt UND Wort) · Name · Messwert, darunter ein Satz
// Erklärung. Bei Hinweis/Problem lässt sich „Was tun“ aufklappen: kurze Schritte und – wo
// sinnvoll – ein Button, der die passende Stelle in Windows öffnet. Das Frontend schickt dafür
// nur die ID; was geöffnet wird, steht fest im Backend (checks/open.rs).
import { backend, errorText } from "../../api";
import { OPEN_LABEL, STATUS_LABEL, statusKind } from "../../checksutil";
import type { Finding } from "../../checktypes";
import { h } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { status } from "../../ui/statusbar";
import { needsAdmin, statusText, tbutton } from "../../ui/widgets";
import { offerAtFinding } from "../../repairutil";
import { repairButton } from "./repair";

/** Öffnen-Button für eine ID aus der festen Liste. */
export function openButton(id: string): HTMLButtonElement {
  return tbutton(OPEN_LABEL[id] ?? "Öffnen", {
    small: true,
    icon: "external",
    onclick: () =>
      void backend
        .checksOpen(id)
        .then(() => status(`${OPEN_LABEL[id] ?? "Geöffnet"} …`))
        .catch((e) => status(errorText(e), "error")),
  });
}

export function findingRow(f: Finding, opts: { open?: boolean } = {}): HTMLElement {
  const kind = statusKind(f.status);
  const actionable = f.status === "hint" || f.status === "problem";
  const value = f.admin ? needsAdmin() : h("span", { class: "chk-value" }, f.value);
  const row = h(
    "div",
    { class: `chk-row chk-${f.status}`, "data-id": f.id },
    h("div", { class: "chk-state" }, statusText(kind, STATUS_LABEL[f.status])),
    h("div", { class: "chk-title" }, f.title),
    h("div", { class: "chk-val" }, value),
  );
  // Erklärung (bei „nicht prüfbar“ der Grund) – „nur mit Adminrechten“ sagt schon alles
  const explain = f.explain && !(f.admin && f.status === "unknown" && f.explain.startsWith("Diese Prüfung braucht")) ? h("div", { class: "chk-explain" }, f.explain) : null;
  const details = f.details.length ? h("ul", { class: "chk-details" }, ...f.details.map((d) => h("li", {}, d))) : null;
  const wrap = h("div", { class: "chk-item" }, row);
  const body = h("div", { class: "chk-body" }, explain, details);

  // Etappe 7: passende Reparatur (nur bei Hinweis/Problem, nur die drei aus repair.rs)
  const repair = offerAtFinding(f);
  if (actionable && (f.steps.length || f.open || repair)) {
    let expanded = opts.open ?? f.status === "problem";
    const toggle = h("button", { class: "disclosure chk-todo-toggle", type: "button", "aria-expanded": String(expanded) }, icon("triangle"), "Was tun");
    const todo = h(
      "div",
      { class: "chk-todo" },
      f.steps.length ? h("ol", { class: "chk-steps" }, ...f.steps.map((s) => h("li", {}, s))) : null,
      f.open || repair ? h("div", { class: "panel-actions" }, f.open ? openButton(f.open) : null, repair ? repairButton(repair) : null) : null,
    );
    todo.hidden = !expanded;
    toggle.addEventListener("click", () => {
      expanded = !expanded;
      toggle.setAttribute("aria-expanded", String(expanded));
      todo.hidden = !expanded;
    });
    body.append(toggle, todo);
  }
  if (body.childElementCount) wrap.append(body);
  return wrap;
}
