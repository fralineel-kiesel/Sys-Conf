// Modul „Übersicht“: Dashboard wie in docs/design/uebersicht-mockup.html.
// Kopf: Hostname, Windows-Version, Admin-Status. Darunter Karten im Raster.
// Echt befüllt sind in Etappe 0 nur die Netzwerk-Karte und der Admin-Status –
// die übrigen Karten sind Platzhalter mit dem Hinweis, in welcher Etappe sie kommen.
import { MODULES } from "../modules";
import { nav } from "../nav";
import { ipv4Dns, ipv4Gateway, maskToPrefix } from "../netutil";
import { onStateChange, primaryAdapter, state, wifiFor } from "../state";
import type { WindowsVersion } from "../types";
import { askRestartAsAdmin } from "../ui/admin";
import { h, replaceChildren } from "../ui/dom";
import { adminBadge, copyable, kvRow, linkButton, pageHead, panel, statusText, tbutton } from "../ui/widgets";

/** "Windows 11 Pro 24H2 · Build 26100.2605" */
export function windowsLabel(w: WindowsVersion | null): string {
  if (!w) return "Windows-Version wird ermittelt …";
  const build = w.ubr ? `${w.build}.${w.ubr}` : String(w.build);
  return [w.name + (w.displayVersion ? ` ${w.displayVersion}` : ""), `Build ${build}`].join(" · ");
}

/** Platzhalter-Karte im Raster: Titel + „Kommt in Etappe X“. */
function placeholderCard(title: string, lines: string[], stage: number): HTMLElement {
  const p = panel(title, { cls: "placeholder-card" });
  p.body.append(...lines.map((l) => h("div", {}, l)), h("div", { class: "card-foot" }, `Kommt in Etappe ${stage}`));
  return p.el;
}

export function createOverview(): HTMLElement {
  const host = h("span", {}, "…");
  const sub = h("div", { class: "page-sub" });
  const reportBtn = tbutton("Bericht exportieren …", { title: "Bericht-Export kommt in Etappe 1 (Modul Infos)" });
  reportBtn.disabled = true;
  const head = pageHead("laptop", host, [sub], [reportBtn]);
  // pageHead legt selbst ein .page-sub an – unseres ersetzt es (wird bei jeder Änderung neu befüllt)
  head.querySelector(".page-sub")?.replaceWith(sub);

  // --- Netzwerk (echt) ---------------------------------------------------------------
  const netCard = panel("NETZWERK", { cls: "kv-split" });
  const healthLink = linkButton("Netz-Health prüfen →", () => nav.startHealth(), "Health-Check im Modul Netz starten");
  const openNet = linkButton("Netz öffnen", () => nav.show("adapters"));

  const stageOf = (id: string) => MODULES.find((m) => m.id === id)?.stage ?? 1;
  const grid = h(
    "div",
    { class: "dash-grid" },
    placeholderCard("SYSTEM", ["Prozessor, Arbeitsspeicher, RAM-Slots, Laufzeit und Aktivierung."], stageOf("infos")),
    placeholderCard("TEMPERATUREN", ["CPU-Paket und SSD mit Verlauf (Quelle: PawnIO, optional)."], stageOf("temps")),
    netCard.el,
    placeholderCard("SPEICHER", ["Belegung der Laufwerke, SMART-Status und geschriebene Datenmenge."], stageOf("infos")),
    placeholderCard("AKKU", ["Zustand in Prozent, Kapazität und Ladezyklen (nur Laptops)."], stageOf("infos")),
    placeholderCard("LETZTE CHECKS", ["Ergebnis der letzten Diagnose mit Ampel und „Was tun“."], stageOf("checks")),
  );

  const view = h("section", { class: "view overview", "data-view": "overview" }, head, grid);

  const render = () => {
    host.textContent = state.hostname || "…";
    host.title = "Computername";
    // Kopfzeile: Windows-Version und Admin-Status
    replaceChildren(
      sub,
      h("span", {}, windowsLabel(state.windows)),
      state.windows && !state.windows.supported ? h("span", { class: "tag-warn" }, "(nicht offiziell unterstützt)") : null,
      h("span", { class: "dim" }, "·"),
      state.isAdmin
        ? adminBadge()
        : h(
            "span",
            { class: "status" },
            "Ohne Adminrechte",
            linkButton("Als Admin neu starten", () => void askRestartAsAdmin(), "Sys-Conf mit Administratorrechten neu starten"),
          ),
    );

    // Netzwerk-Karte: primärer Adapter, IPv4, Gateway, DNS, Status
    const a = primaryAdapter();
    replaceChildren(
      netCard.right,
      state.loading && !state.adapters.length
        ? statusText("off", "lädt …")
        : a
          ? statusText("ok", "Verbunden")
          : statusText("err", "Kein Netz"),
    );
    const dash = () => h("span", { class: "dim" }, "–");
    if (!a) {
      replaceChildren(
        netCard.body,
        kvRow("Adapter", h("span", { class: "dim" }, state.loading ? "lädt …" : "keiner mit Standardgateway")),
        kvRow("IPv4", dash()),
        kvRow("Gateway", dash()),
        kvRow("DNS", dash()),
        h("div", { class: "card-foot row-actions" }, healthLink, openNet),
      );
      return;
    }
    const wifi = wifiFor(a);
    const v4 = a.ipv4[0];
    const prefix = v4 ? maskToPrefix(v4.subnetMask) : null;
    const gw = ipv4Gateway(a) ?? a.gateways[0];
    const dns = ipv4Dns(a);
    const adapterText = wifi?.connected && wifi.ssid ? `${a.name} · ${wifi.ssid}` : a.name;
    replaceChildren(
      netCard.body,
      kvRow("Adapter", h("span", { title: a.description }, adapterText)),
      kvRow("IPv4", v4 ? h("span", {}, copyable(v4.address), prefix !== null ? h("span", { class: "dim" }, ` /${prefix}`) : null) : dash()),
      kvRow("Gateway", gw ? copyable(gw) : dash()),
      kvRow("DNS", dns.length ? copyable(dns[0]) : a.dnsServers[0] ? copyable(a.dnsServers[0]) : dash()),
      h("div", { class: "card-foot row-actions" }, healthLink, openNet),
    );
  };
  onStateChange(render);
  render();
  return view;
}
