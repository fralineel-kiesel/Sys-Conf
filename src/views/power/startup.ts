// Karte „Autostart-Programme“: was beim Anmelden startet. Aus-/Einschalten wie im Task-Manager
// (nur StartupApproved, nie löschen) – und auch das nur vorgemerkt, bis „Anwenden …“.
import { shortPath, startupSummary, TASKMGR_HINT, type Pending } from "../../perfutil";
import type { PerfValue, SettingState, StartupEntry } from "../../perftypes";
import { h } from "../../ui/dom";
import { adminBadge, badge, checkbox, linkButton, statusText, table, tbutton } from "../../ui/widgets";

export interface StartupOptions {
  pending: Pending;
  admin: boolean;
  onToggle?: (id: string, enabled: boolean) => void;
  onTaskmgr?: () => void;
  onRestartAdmin?: () => void;
}

function stateCell(e: StartupEntry, pending: PerfValue | undefined): HTMLElement {
  const on = pending?.k === "bool" ? pending.v : e.enabled;
  if (on === null) return statusText("warn", "unklar");
  const el = statusText(on ? "ok" : "off", on ? "an" : "aus");
  return el;
}

export function startupBody(entries: StartupEntry[], settings: SettingState[], notes: string[], o: StartupOptions): HTMLElement {
  const byId = new Map(settings.map((s) => [s.id, s]));
  const cols = [
    {
      title: "",
      width: "calc(26rem / 12)",
      cell: (e: StartupEntry) => {
        const s = byId.get(e.id);
        const p = o.pending.get(e.id);
        const on = p?.k === "bool" ? p.v : e.enabled === true;
        const c = checkbox("", on, (v) => o.onToggle?.(e.id, v));
        c.setAttribute("aria-label", `${e.name} beim Anmelden starten`);
        c.title = s?.avail === "ok" ? "Beim Anmelden starten (wird erst mit „Anwenden …“ geändert)" : s?.why ?? "";
        if (!s || s.avail !== "ok" || !o.onToggle) {
          c.disabled = true;
          c.setAttribute("aria-disabled", "true");
        }
        return c;
      },
    },
    {
      title: "NAME",
      width: "minmax(12ch, 1fr)",
      cell: (e: StartupEntry) => {
        const s = byId.get(e.id);
        return h(
          "span",
          { class: "perf-st-name" },
          h("span", { title: e.name }, e.name),
          o.pending.has(e.id) ? badge("vorgemerkt", "plain", "Wird erst mit „Anwenden …“ geändert") : null,
          e.fileMissing ? badge("Datei fehlt", "warn", "Das Programm gibt es an diesem Ort nicht mehr.") : null,
          e.protected ? badge(e.source === "hkcu" ? "Sys-Conf" : "Windows", "plain", e.protected) : null,
          s?.avail === "readonly" && !e.protected ? badge("unklar", "warn", s.why) : null,
        );
      },
    },
    {
      title: "BEFEHL / PFAD",
      width: "minmax(0, 1.5fr)",
      // gekürzt; voller Befehl im Tooltip (nur in der Ansicht – der Bericht zeigt nie Argumente)
      cell: (e: StartupEntry) => h("span", { class: "perf-st-path", title: e.command || e.path }, shortPath(e.path || e.command)),
    },
    { title: "HERSTELLER", width: "minmax(10ch, 0.7fr)", cell: (e: StartupEntry) => (e.publisher ? h("span", { class: "perf-st-clip", title: e.publisher }, e.publisher) : h("span", { class: "dim" }, "unbekannt")) },
    { title: "QUELLE", width: "minmax(10ch, 0.6fr)", cell: (e: StartupEntry) => h("span", { class: "perf-st-clip", title: e.sourceLabel }, e.sourceLabel) },
    {
      title: "ZUSTAND",
      // so breit wie nötig (Zustand + Admin-Badge), sonst lief „an Admin“ über den Rand
      width: "minmax(calc(84rem / 12), max-content)",
      cell: (e: StartupEntry) => {
        const s = byId.get(e.id);
        return h("span", { class: "status" }, stateCell(e, o.pending.get(e.id)), s?.avail === "admin" ? adminBadge() : null);
      },
    },
  ];
  const needAdmin = !o.admin && entries.some((e) => byId.get(e.id)?.avail === "admin");
  return h(
    "div",
    { class: "perf-startup" },
    h("div", { class: "perf-st-sum" }, startupSummary(entries)),
    table(cols, entries, "Keine Autostart-Einträge gefunden."),
    ...notes.map((n) => h("div", { class: "dim small" }, n)),
    needAdmin
      ? h("div", { class: "dim small" }, "Einträge für alle Benutzer lassen sich nur mit Adminrechten schalten. ", o.onRestartAdmin ? linkButton("Als Administrator neu starten", o.onRestartAdmin) : null)
      : null,
    h("div", { class: "perf-foot" }, h("span", { class: "dim small" }, TASKMGR_HINT), tbutton("Task-Manager öffnen", { small: true, onclick: o.onTaskmgr })),
  );
}
