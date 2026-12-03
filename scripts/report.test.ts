// Tests des Bericht-Exports (src/report.ts, src/reportsections.ts): npm test
import { escapeHtml, pickSections, renderHtml, renderText, reportFileName, type ReportMeta, type ReportSection } from "../src/report.ts";
import { networkSection, reportMeta, softwareSection, systemSection } from "../src/reportsections.ts";
import type { SystemInfo } from "../src/infotypes.ts";
import type { AdapterInfo } from "../src/types.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) { console.log("FAIL", msg, A, "!=", B); process.exitCode = 1; }
  else console.log("ok  ", msg);
};
const has = (text: string, part: string, msg: string) => eq(text.includes(part), true, msg);
const hasNot = (text: string, part: string, msg: string) => eq(text.includes(part), false, msg);

const meta: ReportMeta = {
  computerName: "LAPTOP-HR-07",
  model: "LENOVO ThinkPad E14 Gen 5",
  serial: "PF4K2M9X",
  createdAt: new Date(2026, 11, 2, 14, 30),
  version: "0.2.0",
  admin: false,
};
const sections: ReportSection[] = [
  { id: "system", title: "System", rows: [{ label: "Hersteller", value: "LENOVO" }, { label: "Leer", value: "  " }], tables: [] },
  {
    id: "software",
    title: "Software",
    rows: [],
    tables: [{ title: "Programme", columns: ["Name", "Version"], rows: [['Tool <Beta> & Co. "Test"', ""], ["<script>alert(1)</script>", "1.0"]] }],
    notes: ["Hinweis mit <b>Tags</b>"],
  },
];

// ---- HTML ----
eq(escapeHtml(`<a href="x">'&'</a>`), "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;", "HTML-Escaping aller Sonderzeichen");
const html = renderHtml(meta, sections);
has(html, "Tool &lt;Beta&gt; &amp; Co. &quot;Test&quot;", "Softwarename escaped");
hasNot(html, "<script>alert", "kein eingeschleustes Script");
hasNot(html, "<b>Tags</b>", "Hinweise escaped");
eq((html.match(/<script/gi) ?? []).length, 0, "kein JavaScript im Bericht");
eq(/(src|href)=["']?https?:/i.test(html) || /@import|url\(/i.test(html), false, "keine externen Ressourcen");
has(html, "@media print", "druckbar");
has(html, '<meta charset="utf-8">', "UTF-8");
has(html, "02.12.2026, 14:30", "Datum de-CH im Kopf");
has(html, "ohne Adminrechte", "Admin-Status im Kopf");
has(html, "Erstellt mit Sys-Conf 0.2.0", "Fusszeile");
has(html, '<span class="na">nicht verfügbar</span>', "leere Werte = nicht verfügbar (HTML)");
hasNot(html, "<dd></dd>", "keine leeren Zellen (Zeilen)");
hasNot(html, "<td></td>", "keine leeren Zellen (Tabellen)");

// ---- Text ----
const text = renderText(meta, sections);
has(text, "== System ==", "Überschrift mit ==");
has(text, "Hersteller: LENOVO", "Label: Wert");
has(text, "Leer:       nicht verfügbar", "ausgerichtet, leer = nicht verfügbar");
has(text, "Computername: LAPTOP-HR-07", "Kopf");
has(text, '  - Tool <Beta> & Co. "Test" | Version: nicht verfügbar', "Tabelle als Liste, Text nicht escaped");
has(text, "Erstellt mit Sys-Conf 0.2.0", "Fusszeile Text");
eq(text.split("\n").every((l) => l.length < 400), true, "keine Riesenzeilen");

// ---- Auswahl und Dateiname ----
eq(pickSections(sections, ["software"]).map((s) => s.id), ["software"], "nur gewählte Abschnitte");
eq(pickSections(sections, ["software", "system"]).map((s) => s.id), ["system", "software"], "Reihenfolge bleibt");
hasNot(renderText(meta, pickSections(sections, ["system"])), "Software", "abgewählter Abschnitt fehlt");
eq(reportFileName("LAPTOP-HR-07", new Date(2026, 11, 2), "html"), "Sys-Conf_LAPTOP-HR-07_2026-12-02.html", "Dateiname HTML");
eq(reportFileName("PC:1/2", new Date(2026, 0, 5), "text"), "Sys-Conf_PC_1_2_2026-01-05.txt", "Dateiname Text, verbotene Zeichen ersetzt");

// ---- Datenschutz: nie Produktschlüssel, öffentliche IP, WLAN-Schlüssel ----
const ok = <T,>(v: T) => ({ s: "ok" as const, v });
const sys: SystemInfo = {
  device: {
    manufacturer: ok("LENOVO"), model: ok("ThinkPad E14 Gen 5"), modelCode: "21JK0047GE", serial: { s: "empty", raw: "Default string" },
    chassis: ok("Notebook"), portable: true, boardManufacturer: ok("LENOVO"), boardModel: ok("21JK"), biosVendor: ok("LENOVO"),
    biosVersion: ok("R2AET35W"), biosDate: ok("2024-03-14"), bootMode: ok("UEFI"), secureBoot: ok("on"), tpm: ok({ present: true, version: "2.0", ready: true }),
  },
  windows: {
    installDate: ok(1700000000), bootTime: ok(1764600000), uptimeSec: ok(3600), fastStartup: false,
    activation: ok("activated"), license: ok("OEM"), partialKey: ok("T83GX"),
  },
  user: { computerName: "LAPTOP-HR-07", userName: ok("x\\y"), adminMember: ok(true), elevated: false, joinType: ok("workgroup"), joinName: ok("WORKGROUP") },
  region: { uiLanguage: ok("de-CH"), format: ok("de-CH"), timeZone: { s: "na", why: "x" }, keyboards: ok(["Deutsch (Schweiz)"]), keyboardActive: ok("Deutsch (Schweiz)") },
};
const sysText = renderText(meta, [systemSection(sys, null)]);
hasNot(sysText, "T83GX", "kein Teil des Produktschlüssels im Bericht");
has(sysText, "Lizenzart:", "nur die Lizenzart");
has(sysText, "Seriennummer:          nicht hinterlegt", "Platzhalter = nicht hinterlegt");
has(sysText, "Zeitzone:               nicht verfügbar".replace("               ", "              "), "fehlender Wert = nicht verfügbar");
has(sysText, "BIOS/UEFI:              LENOVO R2AET35W vom 14.03.2024".replace("              ", "             "), "BIOS-Datum de-CH");
eq(reportMeta(sys, "LAPTOP-HR-07", "0.2.0", true).serial, "nicht hinterlegt", "Kopf: Seriennummer-Platzhalter");
eq(reportMeta(undefined, "PC", "0.2.0", false).model, "nicht verfügbar", "Kopf ohne Systemdaten");

const adapter: AdapterInfo = {
  id: "1", name: "WLAN", description: "Intel AX201", connected: true, mac: "A4-C3-F0-12-34-56",
  ipv4: [{ address: "192.168.1.42", subnetMask: "255.255.255.0" }], ipv6: ["2a02::1"], gateways: ["192.168.1.1"],
  dnsServers: ["192.168.1.1"], dhcpEnabled: true, dhcpServer: "192.168.1.1", leaseObtained: null, leaseExpires: null, dnsSuffix: "",
};
const netText = renderText(meta, [networkSection([adapter])]);
has(netText, "192.168.1.42 /24", "IPv4 mit Maske");
has(netText, "MAC-Adresse: A4-C3-F0-12-34-56", "MAC");
has(netText, "DHCP: ja (192.168.1.1)", "DHCP");
hasNot(netText.toLowerCase(), "öffentlich: ", "keine öffentliche IP");
eq(softwareSection([{ name: "A", version: null, publisher: null, installDate: null, source: "user", hidden: false }, { name: "KB1", version: null, publisher: null, installDate: null, source: "machine", hidden: true }]).tables[0].rows.length, 1, "Software ohne versteckte Einträge");
