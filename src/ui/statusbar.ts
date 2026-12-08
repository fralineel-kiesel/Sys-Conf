// Statusleiste unten (wie in der Design-Vorlage):
//   links:  Admin-Status ("Ohne Adminrechte – einige Funktionen sind gesperrt")
//           │ letzte Rückmeldung (z. B. "kopiert: 192.168.1.42")
//   rechts: Ping-Monitor ("Monitor: 4 Ziele, 1 DOWN"), Update-Hinweis, "Sys-Conf 0.1.0"
// Ersetzt Toasts: eine Rückmeldung bleibt stehen bis zur nächsten – oder bis zum Modulwechsel
// (Meldungen gehören zu ihrem Modul, Regeln in statusmsg.ts).
import { isTauri } from "../api";
import { nav } from "../nav";
import { onStateChange, state } from "../state";
import { acceptMsg, keepOnSwitch, type StatusMsg } from "../statusmsg";
import { h } from "./dom";
import { statusDot } from "./widgets";

export type MsgKind = "info" | "ok" | "error";

const msgEl = h("span", { class: "sb-msg", role: "status", "aria-live": "polite" });

let shown: StatusMsg | null = null;

/**
 * Rückmeldung in der Statusleiste anzeigen. Bleibt stehen bis zur nächsten oder bis zum Modulwechsel.
 * `owner`: Modul, zu dem die Meldung gehört (Standard: das offene Modul). Für Meldungen, die
 * nach einer längeren Arbeit kommen (z. B. „Prüfung fertig“), das eigene Modul angeben – ist es
 * nicht mehr offen, wird die Meldung verworfen. `APP_OWNER` = bleibt beim Modulwechsel stehen.
 */
export function status(text: string, kind: MsgKind = "info", owner?: string): void {
  const m = acceptMsg(text, kind, owner, nav.current());
  if (!m) return;
  shown = m;
  msgEl.textContent = text;
  msgEl.title = text;
  msgEl.className = `sb-msg msg-${kind}`;
}

/** Modulwechsel (main.ts): Meldungen des alten Moduls verschwinden. */
export function statusModuleChanged(next: string | null): void {
  if (keepOnSwitch(shown, next)) return;
  shown = null;
  msgEl.textContent = "";
  msgEl.title = "";
  msgEl.className = "sb-msg";
}

const sep = () => h("span", { class: "sb-sep" }, "│");

const monitorEl = h("span", { class: "sb-monitor" });
monitorEl.hidden = true;

/** Ping-Monitor-Zusammenfassung (null = Monitor läuft nicht → ausblenden). */
export function setMonitorSummary(s: { total: number; down: number } | null): void {
  monitorEl.hidden = s === null;
  if (!s) return;
  monitorEl.replaceChildren(
    statusDot(s.down > 0 ? "err" : "ok"),
    `Monitor: ${s.total} ${s.total === 1 ? "Ziel" : "Ziele"}, `,
    h("span", { class: s.down > 0 ? "tag-err" : "" }, `${s.down} DOWN`),
    sep(),
  );
}

const updateEl = h("span", { class: "sb-update" });
updateEl.hidden = true;

/** Update-Hinweis setzen (null = ausblenden). Klick öffnet die Release-Seite. */
export function setUpdateIndicator(u: { text: string; onclick: () => void } | null): void {
  updateEl.hidden = u === null;
  if (!u) return updateEl.replaceChildren();
  updateEl.replaceChildren(
    h("button", { class: "sb-link", type: "button", title: "Release-Seite im Browser öffnen", onclick: u.onclick }, u.text),
    sep(),
  );
}

export function createStatusbar(): HTMLElement {
  const admin = h("span", { class: "sb-admin" });
  const render = () => {
    admin.textContent = state.isAdmin ? "Mit Administratorrechten" : "Ohne Adminrechte – einige Funktionen sind gesperrt";
    admin.title = state.isAdmin ? "Sys-Conf läuft als Administrator" : "Sys-Conf läuft ohne Administratorrechte (Toolbar: „Als Admin“)";
  };
  onStateChange(render);
  render();

  return h(
    "footer",
    { class: "statusbar" },
    admin,
    sep(),
    msgEl,
    h("span", { class: "spacer" }),
    monitorEl,
    updateEl,
    !isTauri ? h("span", { class: "sb-version dim" }, "Mock-Modus") : null,
    !isTauri ? sep() : null,
    h("span", { class: "sb-version" }, `Sys-Conf ${__APP_VERSION__}`),
  );
}
