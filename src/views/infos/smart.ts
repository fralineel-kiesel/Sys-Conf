// Infos → Laufwerke: aufklappbare „SMART-Details“ je physischem Laufwerk.
// * Geladen wird erst beim Aufklappen (lazy) – bzw. beim Erzeugen eines Berichts.
// * Ergebnis bleibt im Speicher bis F5 (wie alles im Modul Infos).
// * Ein Fehler (USB, RST/VMD, Adminrechte) zeigt den Grund, nie eine Fehlerseite.
import { backend, errorText } from "../../api";
import type { PhysicalDisk, Val } from "../../infotypes";
import { ataValueText, nvmeRows } from "../../tempsutil";
import type { AtaAttr, SmartDetails } from "../../temptypes";
import { h, replaceChildren } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { kvRow, needsAdmin, statusText, table, valView } from "../../ui/widgets";

const cache = new Map<number, Promise<Val<SmartDetails>>>();

/** SMART eines Laufwerks laden (einmal; `force` = neu lesen). Scheitert nie – Fehler → „nicht verfügbar“. */
export function loadSmart(index: number, force = false): Promise<Val<SmartDetails>> {
  let p = cache.get(index);
  if (!p || force) {
    p = backend.smartDetails(index).catch((e): Val<SmartDetails> => ({ s: "na", why: errorText(e) }));
    cache.set(index, p);
  }
  return p;
}

/** F5 im Reiter Laufwerke: alles vergessen (aufgeklappte Blöcke laden neu). */
export function clearSmart(): void {
  cache.clear();
}

/** Inhalt der SMART-Details (auch für die Galerie). */
export function smartContent(v: Val<SmartDetails>): HTMLElement {
  if (v.s === "admin") return h("div", {}, needsAdmin(), h("p", { class: "info-note" }, "SATA-Laufwerke geben SMART-Werte nur mit Administratorrechten heraus."));
  if (v.s !== "ok") return h("p", { class: "info-note" }, "nicht verfügbar", v.s === "na" ? ` – ${v.why}` : "");
  const d = v.v;
  const parts: HTMLElement[] = [];
  if (d.nvme) {
    parts.push(
      h(
        "div",
        { class: "kv-compact-wide" },
        ...nvmeRows(d.nvme).map((r) => kvRow(r.label, h("span", { class: r.kind ? `tag-${r.kind}` : "" }, r.value))),
      ),
    );
  }
  if (d.ata) parts.push(ataTable(d.ata));
  if (d.marks.length) parts.push(h("div", { class: "smart-marks" }, ...d.marks.map((m) => statusText(m.level, m.text))));
  parts.push(h("p", { class: "info-note" }, d.protocol === "nvme" ? "Quelle: NVMe-Gesundheitslog (Log-Seite 02h)." : "Quelle: ATA-SMART-Attribute (Rohwerte, teils herstellerabhängig)."));
  return h("div", {}, ...parts);
}

export function ataTable(list: AtaAttr[]): HTMLElement {
  return table(
    [
      { title: "ID", width: "5ch", align: "right", cell: (a: AtaAttr) => String(a.id) },
      { title: "Attribut", width: "minmax(0, 2fr)", cell: (a) => a.name },
      { title: "Rohwert", width: "minmax(0, 1.4fr)", cell: (a) => h("span", { class: a.mark ? `tag-${a.mark}` : "" }, ataValueText(a)) },
      { title: "Normiert", width: "minmax(0, 0.7fr)", align: "right", cell: (a) => h("span", { class: "dim", title: "Normierter Wert / schlechtester Wert (herstellerabhängig)" }, `${a.current} / ${a.worst}`) },
    ],
    list,
    "Das Laufwerk meldet keines der angezeigten Attribute.",
  );
}

/** Aufklappbarer Block für ein Laufwerk. `openSet` merkt sich, was aufgeklappt ist
 *  (die Tabelle wird neu gezeichnet, sobald die Gesundheit eintrifft). */
export function smartBlock(d: PhysicalDisk, title: string, openSet: Set<number>): HTMLElement {
  const body = h("div", { class: "smart-body" });
  const btn = h("button", { class: "disclosure", type: "button", "aria-expanded": "false" }, icon("triangle"), `SMART-Details – ${title}`);
  const set = (open: boolean) => {
    btn.setAttribute("aria-expanded", String(open));
    body.hidden = !open;
    if (open) openSet.add(d.index);
    else openSet.delete(d.index);
    if (!open || body.childElementCount) return;
    const timer = window.setTimeout(() => replaceChildren(body, h("p", { class: "loading-note" }, "lädt …")), 300);
    void loadSmart(d.index).then((v) => {
      window.clearTimeout(timer);
      // Seriennummer hier VOLLSTÄNDIG (darf umbrechen) – in der Tabelle darüber ist sie gekürzt
      replaceChildren(body, h("div", { class: "kv-compact-wide smart-serial" }, kvRow("Seriennummer", valView(d.serial, { breakable: true }))), smartContent(v));
    });
  };
  btn.addEventListener("click", () => set(btn.getAttribute("aria-expanded") !== "true"));
  set(openSet.has(d.index));
  return h("div", { class: "smart-block" }, btn, body);
}
