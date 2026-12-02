// Galerie aller Bausteine – nur im Mock-Modus: npm run dev → http://localhost:1420/?gallery=1
// Zum schnellen Prüfen des Stils im Browser. Nichts davon löst echte Aktionen aus.
import { h } from "../ui/dom";
import { icon, type IconName } from "../ui/icons";
import { createLatencyGraph } from "../ui/latencygraph";
import { confirmDialog } from "../ui/modal";
import { openPalette } from "../ui/palette";
import { openReportDialog } from "../ui/reportdialog";
import { status } from "../ui/statusbar";
import {
  adminBadge,
  badge,
  checkbox,
  choice,
  copyable,
  dangerBadge,
  kvRow,
  linkButton,
  needsAdmin,
  notSetBadge,
  pageHead,
  panel,
  progress,
  prompt,
  radio,
  searchField,
  statusDot,
  statusText,
  table,
  tabs,
  tag,
  tbutton,
  texButton,
  unavailable,
  valView,
  win11Badge,
  winOnly11,
} from "../ui/widgets";

/** Farbfelder: liest die Variablen aus styles.css, damit die Galerie nie veraltet. */
const SWATCHES = [
  "--window-bg", "--card-bg", "--text", "--text-dim", "--link", "--line",
  "--ok-text", "--warn-text", "--err-text", "--sidebar-bg", "--sel-bg", "--chrome-bg",
  "--btn-bg", "--aqua-bg", "--tex-bg", "--statusbar-bg", "--progress-fill", "--table-stripe",
];

const ICONS: IconName[] = [
  "home", "info", "temp", "globe", "check", "gauge", "window", "sliders",
  "back", "forward", "refresh", "report", "shield", "compact", "search", "terminal", "copy", "folder", "lock",
];

export function createGallery(): HTMLElement {
  const section = (title: string, ...children: (Node | string | null)[]) => panel(title, {}, ...children).el;
  const row = (...children: (Node | string | null)[]) => h("div", { class: "gallery-row" }, ...children);

  // Farben
  const swatches = h(
    "div",
    { class: "swatches" },
    ...SWATCHES.map((v) => {
      const c = h("div", { class: "swatch-color" });
      c.style.background = `var(${v})`; // CSSOM – Farbe kommt aus der Variable
      return h("div", { class: "swatch" }, c, v);
    }),
  );

  // Buttons
  const disabledBtn = tbutton("Deaktiviert");
  disabledBtn.disabled = true;
  const reportTex = texButton("Bericht", "report");
  reportTex.disabled = true;

  // Graph mit Beispieldaten
  const graph = createLatencyGraph();
  const sample = Array.from({ length: 80 }, (_, i) => (i % 17 === 9 ? null : 8 + Math.round(10 * Math.abs(Math.sin(i / 5)))));
  requestAnimationFrame(() => graph.render(sample, 20));
  const mini = createLatencyGraph({ mini: true });
  requestAnimationFrame(() => mini.render(sample, 20));

  const search = searchField("Suchen (Strg+K)");
  const input = h("input", { class: "tinput", type: "text", placeholder: "IP-Adresse oder Hostname" });
  const disabledInput = h("input", { class: "tinput tinput-short", type: "text", value: "deaktiviert", disabled: true });
  const select = h("select", { class: "tselect" }, h("option", {}, "Alle Adapter"), h("option", {}, "WLAN"), h("option", {}, "Ethernet"));
  const disabledCheck = checkbox("Deaktiviert", false, () => {});
  disabledCheck.disabled = true;

  const win11Btn = tbutton("Funktion (nur Win 11)");

  return h(
    "section",
    { class: "view gallery", "data-view": "gallery" },
    pageHead("palette", "Galerie der Bausteine", [h("span", {}, "Nur im Mock-Modus (?gallery=1). Massgebend: docs/design/uebersicht-mockup.html")]),
    h(
      "div",
      { class: "stack" },
      section("FARBEN (CSS-VARIABLEN)", swatches),
      section(
        "BUTTONS",
        row(tbutton("Normaler Button"), tbutton("Standard-Button", { primary: true }), disabledBtn, tbutton("Klein", { small: true })),
        row(
          h("span", { class: "tex-group" }, texButton("Zurück", "back", { iconOnly: true }), texButton("Vorwärts", "forward", { iconOnly: true })),
          texButton("Aktualisieren", "refresh"),
          reportTex,
          texButton("Als Admin", "shield"),
          linkButton("Netz-Health prüfen →", () => status("Link geklickt")),
        ),
        row(
          tbutton("Dialog zeigen", { onclick: () => void confirmDialog({ title: "Einstellungen zurücksetzen?", message: "Schriftgrösse, Ping-Ziel und Start-Ansicht werden auf die Standardwerte zurückgesetzt.", confirmText: "Zurücksetzen" }) }),
          tbutton("Gefährlicher Dialog", { onclick: () => void confirmDialog({ title: "Adapter neu starten?", message: "Die Verbindung wird kurz unterbrochen.\n\nnetsh interface set interface \"WLAN\" admin=disabled", confirmText: "Neu starten", danger: true }) }),
          tbutton("Befehlspalette", { onclick: () => openPalette() }),
          tbutton("Bericht-Dialog (Sheet mit Checkboxen)", { onclick: () => void openReportDialog() }),
        ),
      ),
      section(
        "SEGMENTED CONTROL",
        tabs([{ value: "a", label: "Ping" }, { value: "b", label: "Traceroute" }, { value: "c", label: "DNS" }, { value: "d", label: "Health" }], "a", () => {}).el,
        row(choice([2, 4, 8, 16, 32].map((n) => ({ value: n, label: String(n) })), 4, () => {}).el, choice([{ value: "1", label: "1 s" }, { value: "2", label: "2 s" }, { value: "5", label: "5 s" }], "2", () => {}, { small: true }).el),
      ),
      h(
        "div",
        { class: "panel-grid" },
        panel(
          "KARTE MIT WERTEN",
          { right: [statusText("ok", "Verbunden")], cls: "kv-split" },
          kvRow("Adapter", "WLAN · Intel AX211"),
          kvRow("IPv4", copyable("192.168.1.42")),
          kvRow("Gateway", copyable("192.168.1.1")),
          h("div", { class: "card-foot" }, linkButton("Netz-Health prüfen →", () => {})),
        ).el,
        panel(
          "KARTE (NETZ-STIL)",
          { right: [badge("PRIMÄR"), tag("[ONLINE]", "ok"), tag("[DHCP]")] },
          kvRow("Physische Adresse", copyable("A4-C3-F0-12-34-56")),
          kvRow("IPv4-Adresse", copyable("192.168.1.42")),
          kvRow("DNS-Server", copyable("192.168.1.1"), copyable("1.1.1.1")),
        ).el,
      ),
      // Testfall Umbruch: kurze Werte (IPv4, MAC) dürfen nie umbrechen, IPv6 nur nach „:“
      section(
        "WERTE: SCHMAL UND BREIT",
        h("p", { class: "dim small" }, "IPv4, MAC und Seriennummer brechen nie um; IPv6 und lange Texte nur, wenn der Platz fehlt (IPv6 nach „:“)."),
        h(
          "div",
          { class: "gallery-row gallery-top" },
          ...["gallery-narrow", "gallery-wide"].map((cls) =>
            panel(
              cls === "gallery-narrow" ? "SCHMAL" : "BREIT",
              { cls: `${cls} kv-compact` },
              kvRow("IPv4", copyable("185.148.124.50")),
              kvRow("MAC", copyable("A4-C3-F0-12-34-56")),
              kvRow("IPv6", copyable("2a02:1210:5e0c:a100:1c2d:3e4f:5a6b:7c8d")),
              kvRow("Serie", copyable("PF4K2M9X")),
              kvRow("Text", h("span", {}, "Ein langer Text mit Leerzeichen bricht ganz normal zwischen den Wörtern um, wenn die Karte schmal ist.")),
            ).el,
          ),
        ),
      ),
      // Modul Infos: Werte mit Zustand (ok · nicht verfügbar · nicht hinterlegt · nur Admin)
      section(
        "WERTE MIT ZUSTAND (MODUL INFOS)",
        kvRow("Vorhanden", valView({ s: "ok", v: "PF4K2M9X" })),
        kvRow("Nicht verfügbar", unavailable("Grund im Tooltip, z. B. „Die Firmware liefert diesen Wert nicht.“")),
        kvRow("Nicht hinterlegt", notSetBadge("To Be Filled By O.E.M.")),
        kvRow("Nur Admin", needsAdmin()),
        kvRow("Warn-Badge", row(badge("Kein Hersteller-Treiber", "warn"), badge("verlötet"), badge("System"), badge("Netzlaufwerk"))),
        kvRow("Belegung", row(h("span", { class: "meter" }, progress(0.66), h("span", { class: "meter-text" }, "66 %")))),
      ),
      section(
        "EINGABEFELDER",
        kvRow("Textfeld", input),
        kvRow("Deaktiviert", disabledInput),
        kvRow("Suchfeld", search.el),
        kvRow("Auswahl", h("span", { class: "select-wrap" }, select)),
        kvRow("Checkbox", row(checkbox("Getrennte Adapter ausblenden", true, () => {}), checkbox("Mit Windows starten", false, () => {}), disabledCheck)),
        kvRow("Radio", radio([{ value: "a", label: "WPA2" }, { value: "b", label: "WPA3" }, { value: "c", label: "Offen" }], "a", () => {})),
      ),
      section(
        "STATUS, BADGES, FORTSCHRITT",
        row(statusText("ok", "Verbunden"), statusText("warn", "Neustart ausstehend"), statusText("err", "Getrennt"), statusText("off", "Unbekannt")),
        row(statusDot("ok"), statusDot("warn"), statusDot("err"), statusDot("off"), tag("[UP]", "ok"), tag("[DOWN]", "err"), tag("[WARNUNG]", "warn"), tag("[GESTOPPT]", "dim")),
        row(adminBadge(), dangerBadge(), win11Badge(), badge("PRIMÄR"), badge("Kommt in Etappe 1"), tag("[GESPERRT] Netz ist grösser als /22", "err")),
        row(h("span", { class: "dim" }, "Nur Windows 11 (unter Windows 10):"), winOnly11(win11Btn, false)),
        kvRow("Belegt", progress(0.66)),
        kvRow("Warnung", progress(0.87, { kind: "warn" })),
        kvRow("Kritisch", progress(0.95, { kind: "err" })),
        kvRow("Signal", h("span", { class: "hbar" }, progress(0.72, { inline: true }), " 72 %")),
      ),
      section(
        "TABELLE",
        table(
          [
            { title: "IP-ADRESSE", width: "minmax(0, 1fr)", cell: (r: string[]) => copyable(r[0]) },
            { title: "MAC-ADRESSE", width: "minmax(0, 1.2fr)", cell: (r: string[]) => r[1] },
            { title: "TYP", width: "minmax(0, 0.8fr)", cell: (r: string[]) => r[2], sorted: "asc", onSort: () => {} },
            { title: "STATUS", width: "minmax(0, 0.8fr)", cell: (r: string[]) => tag(r[3], r[3] === "[UP]" ? "ok" : "err") },
          ],
          [
            ["192.168.1.1", "3C-A6-2F-11-22-33", "dynamisch", "[UP]"],
            ["192.168.1.20", "AA-BB-CC-01-02-03", "dynamisch", "[UP]"],
            ["192.168.1.37", "D8-BB-C1-98-76-54", "statisch", "[DOWN]"],
            ["192.168.1.255", "FF-FF-FF-FF-FF-FF", "statisch", "[UP]"],
          ],
        ),
      ),
      section("GRAPH (PING, TRAFFIC, WLAN-SIGNAL)", kvRow("Verlauf", graph.el), kvRow("Mini", mini.el), prompt("ping -n 4 1.1.1.1").el),
      section("ICONS (EIGENE STRICH-SVGS)", h("div", { class: "gallery-row gallery-icons" }, ...ICONS.map((n) => h("span", { title: n }, icon(n, "dark"))))),
    ),
  );
}
