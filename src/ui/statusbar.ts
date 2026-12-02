// Statusleiste unten (wie in der Design-Vorlage):
//   links:  Admin-Status ("Ohne Adminrechte – einige Funktionen sind gesperrt")
//           │ letzte Rückmeldung (z. B. "kopiert: 192.168.1.42")
//   rechts: Ping-Monitor ("Monitor: 4 Ziele, 1 DOWN"), Update-Hinweis, "Sys-Conf 0.1.0"
// Ersetzt Toasts: jede Rückmeldung bleibt stehen bis zur nächsten.
import { isTauri } from "../api";
import { onStateChange, state } from "../state";
import { h } from "./dom";
import { statusDot } from "./widgets";

export type MsgKind = "info" | "ok" | "error";

const msgEl = h("span", { class: "sb-msg", role: "status", "aria-live": "polite" });

/** Rückmeldung in der Statusleiste anzeigen. Bleibt stehen bis zur nächsten. */
export function status(text: string, kind: MsgKind = "info"): void {
  msgEl.textContent = text;
  msgEl.title = text;
  msgEl.className = `sb-msg msg-${kind}`;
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
