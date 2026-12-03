// Infos → System: Gerät, Firmware & Sicherheit, Windows, Benutzer, Region.
import { fmtDate, fmtDateTime, fmtUptime } from "../../format";
import { info } from "../../infostore";
import { activationLabel, joinLabel, keyboardParts, ok, secureBootLabel, tpmLabel, valTip, windowsLabel } from "../../infoutil";
import type { SystemInfo, Val } from "../../infotypes";
import { onStateChange, state } from "../../state";
import { copyText, h, replaceChildren } from "../../ui/dom";
import { status } from "../../ui/statusbar";
import { kvRow, panel, statusText, tbutton, valView } from "../../ui/widgets";
import { lazyTab, type TabView } from "./common";

/** Seriennummer in die Zwischenablage (Button und Befehlspalette). */
export async function copySerial(): Promise<void> {
  try {
    const s = ok((await info.load("system")).device.serial);
    if (!s) return status("Keine Seriennummer hinterlegt", "error");
    if (await copyText(s)) status(`Seriennummer kopiert: ${s}`, "ok");
    else status("Kopieren fehlgeschlagen", "error");
  } catch (err) {
    status(String(err), "error");
  }
}

/** Wert mit Status-Punkt (Aktivierung, Secure Boot, TPM). */
function statusVal<T>(v: Val<T>, label: (x: T) => { text: string; kind: "ok" | "warn" | "err" | "off" }): HTMLElement {
  if (v.s !== "ok") return valView(v);
  const l = label(v.v);
  return statusText(l.kind, l.text);
}

export function createSystem(): TabView {
  const body = h("div", { class: "panel-grid" });
  const el = h("div", { class: "subview", "data-view": "info-system" }, body);
  let last: SystemInfo | null = null;

  const render = (d: SystemInfo) => {
    last = d;
    const dev = d.device;
    const w = d.windows;

    // --- Gerät: Seriennummer gross, Klick kopiert --------------------------------
    const serialBig = valView(dev.serial, { cls: "serial-big" });
    const copyBtn = tbutton("Seriennummer kopieren", { small: true, onclick: () => void copySerial() });
    copyBtn.disabled = ok(dev.serial) === undefined;
    const model = h("span", { class: "row-actions wrap-actions" }, valView(dev.model), dev.modelCode ? h("span", { class: "dim" }, `(${dev.modelCode})`) : null);
    const board = [ok(dev.boardManufacturer), ok(dev.boardModel)].filter(Boolean).join(" ");
    const bios = [ok(dev.biosVendor), ok(dev.biosVersion)].filter(Boolean).join(" ");
    const device = panel(
      "GERÄT",
      {},
      kvRow("Hersteller", valView(dev.manufacturer)),
      kvRow("Modell", model),
      kvRow("Seriennummer", h("div", { class: "serial-row" }, serialBig, copyBtn)),
      kvRow("Gehäusetyp", valView(dev.chassis, { copy: false })),
      kvRow("Mainboard", board ? valView({ s: "ok", v: board }) : valView(dev.boardModel)),
      kvRow(
        "BIOS/UEFI",
        bios ? valView({ s: "ok", v: bios }) : valView(dev.biosVersion),
        dev.biosDate.s === "ok" ? h("span", { class: "dim" }, `vom ${fmtDate(dev.biosDate.v)}`) : null,
      ),
    );

    // --- Firmware & Sicherheit ------------------------------------------------------
    const security = panel(
      "FIRMWARE & SICHERHEIT",
      {},
      kvRow("Startmodus", valView(dev.bootMode, { copy: false })),
      kvRow("Secure Boot", statusVal(dev.secureBoot, secureBootLabel)),
      kvRow("TPM", statusVal(dev.tpm, tpmLabel)),
      h("p", { class: "info-note" }, "„Bereit“ heisst: Windows kann das TPM ansprechen. Den genauen Einrichtungsstatus zeigt tpm.msc."),
    );

    // --- Windows ------------------------------------------------------------------
    const uptime = valView(w.uptimeSec, { fmt: fmtUptime, copy: false });
    uptime.title = w.fastStartup
      ? "Schnellstart ist eingeschaltet: Herunterfahren zählt nicht als Neustart – die Laufzeit läuft weiter. Nur „Neu starten“ setzt sie zurück."
      : "Zeit seit dem letzten Start von Windows.";
    const license =
      w.license.s === "ok"
        ? h(
            "span",
            {},
            w.license.v,
            w.partialKey.s === "ok" ? h("span", { class: "dim" }, " · Schlüssel endet auf ") : null,
            w.partialKey.s === "ok" ? valView(w.partialKey) : null,
          )
        : valView(w.license);
    const installed = valView(w.installDate, { fmt: fmtDate, copy: false });
    installed.title = valTip(w.installDate) || "Achtung: Grosse Funktionsupdates (z. B. 23H2 → 24H2) setzen dieses Datum neu.";
    const windows = panel(
      "WINDOWS",
      {},
      kvRow("Version", h("span", {}, windowsLabel(state.windows))),
      kvRow("Installiert am", installed),
      kvRow("Letzter Neustart", valView(w.bootTime, { fmt: fmtDateTime, copy: false })),
      kvRow("Laufzeit", uptime, w.fastStartup ? h("span", { class: "dim small" }, "Schnellstart an – siehe Tooltip") : null),
      kvRow("Aktivierung", statusVal(w.activation, activationLabel)),
      kvRow("Lizenz", license),
    );

    // --- Benutzer & Zugehörigkeit ----------------------------------------------------
    const u = d.user;
    const adminText =
      u.adminMember.s === "ok"
        ? h(
            "span",
            {},
            u.adminMember.v ? "Ja" : "Nein (Standardbenutzer)",
            h("span", { class: "dim" }, u.elevated ? " · Sys-Conf läuft mit Adminrechten" : " · Sys-Conf läuft ohne Adminrechte"),
          )
        : valView(u.adminMember);
    const user = panel(
      "BENUTZER & ZUGEHÖRIGKEIT",
      {},
      kvRow("Computername", valView({ s: "ok", v: u.computerName })),
      kvRow("Angemeldet", valView(u.userName)),
      kvRow("Administrator", adminText),
      kvRow(
        u.joinType.s === "ok" ? joinLabel(u.joinType.v) : "Domäne",
        u.joinType.s === "ok" && u.joinType.v === "none" ? h("span", { class: "dim" }, "–") : valView(u.joinName),
      ),
    );

    // --- Region -----------------------------------------------------------------------
    const r = d.region;
    // Aktives Layout gross, die übrigen installierten gedimmt dahinter
    const kb = keyboardParts(r);
    const keyboards = kb.active
      ? [h("span", {}, kb.active, kb.others.length ? h("span", { class: "dim" }, ` · weitere: ${kb.others.join(", ")}`) : null)]
      : r.keyboards.s === "ok"
        ? r.keyboards.v.map((k, i) => h("span", {}, k, i === 0 && r.keyboards.s === "ok" && r.keyboards.v.length > 1 ? h("span", { class: "dim" }, " (Standard)") : null))
        : [valView(r.keyboards)];
    const region = panel(
      "REGION",
      {},
      kvRow("Windows-Sprache", valView(r.uiLanguage, { copy: false })),
      kvRow("Region (Formate)", valView(r.format, { copy: false })),
      kvRow("Zeitzone", valView(r.timeZone, { copy: false })),
      kvRow("Tastatur", ...keyboards),
    );

    replaceChildren(body, device.el, windows.el, security.el, user.el, region.el);
  };

  const tab = lazyTab("system", render, body);
  // Windows-Version kommt aus dem App-Zustand (Etappe 0) – nachziehen, wenn sie eintrifft
  let winText = windowsLabel(state.windows);
  onStateChange(() => {
    const now = windowsLabel(state.windows);
    if (now === winText) return;
    winText = now;
    if (last) render(last);
  });
  return { el, ...tab };
}
