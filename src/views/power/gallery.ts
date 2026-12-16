// Galerie-Beispiele des Moduls Leistung (?gallery=1) – nur Anzeige, nichts wird angewendet.
import type { PerfRow } from "../../perfutil";
import type { ApplyResult, HistoryInfo, ModeInfo, Plan, StartupEntry } from "../../perftypes";
import { h } from "../../ui/dom";
import { icon } from "../../ui/icons";
import { status } from "../../ui/statusbar";
import { driftNotice, modeBody, pendingBar, settingRow } from "./parts";
import { historyContent, planPreview, resultView } from "./sheet";
import { startupBody } from "./startup";

type Section = (title: string, ...children: (Node | string | null)[]) => HTMLElement;

const B = (v: boolean) => ({ k: "bool" as const, v });

function row(over: Partial<PerfRow>): PerfRow {
  return {
    key: "g",
    ids: ["g"],
    label: "Schatten unter Fenstern",
    help: "Fenster werfen einen Schatten.",
    kind: "toggle",
    group: "visual",
    value: B(true),
    mixed: false,
    unset: false,
    avail: "ok",
    why: "",
    admin: false,
    relogin: false,
    win11Only: false,
    options: [],
    ...over,
  };
}

const MODES: ModeInfo[] = [
  { id: "saver", label: "Sparsam", summary: "Spart Strom: Energiemodus „Beste Energieeffizienz“; Animationen, Schatten und Transparenz aus.", targets: [], notes: [] },
  { id: "balanced", label: "Ausgewogen", summary: "Windows-Standard: Energiemodus „Ausgewogen“; alle visuellen Effekte und Transparenz an.", targets: [], notes: [] },
  {
    id: "performance",
    label: "Leistung",
    summary: "Volle Leistung: Energiemodus „Beste Leistung“ (auch im Akkubetrieb); Animationen, Schatten und Transparenz aus.",
    targets: [],
    notes: ["Im Akkubetrieb verbraucht dieser Modus deutlich mehr Strom, der Akku ist schneller leer."],
  },
];

const PLAN: Plan = {
  id: 1,
  label: "Modus Leistung angewendet",
  restore: false,
  changes: 3,
  notes: ["Im Akkubetrieb verbraucht dieser Modus deutlich mehr Strom, der Akku ist schneller leer.", "1 Einstellung braucht Adminrechte und wird übersprungen."],
  steps: [
    { id: "power.mode.ac", label: "Energiemodus am Netz", group: "power", from: null, to: B(true), fromText: "Ausgewogen", toText: "Beste Leistung", action: "change", reason: "", notes: [], admin: false, uiGroup: null },
    { id: "visual.dropshadow", label: "Schatten unter Fenstern", group: "visual", from: null, to: B(false), fromText: "an", toText: "aus", action: "change", reason: "", notes: [], admin: false, uiGroup: null },
    { id: "startup:hkcu:Spotify", label: "Spotify", group: "startup", from: null, to: B(false), fromText: "eingeschaltet", toText: "ausgeschaltet", action: "change", reason: "", notes: ["wirkt nach erneuter Anmeldung"], admin: false, uiGroup: null },
    { id: "power.faststart", label: "Schnellstart", group: "power", from: null, to: B(false), fromText: "an", toText: "aus", action: "skip", reason: "Braucht Adminrechte.", notes: [], admin: true, uiGroup: null },
    { id: "visual.minmax", label: "Fenster animieren", group: "visual", from: null, to: B(false), fromText: "aus", toText: "aus", action: "same", reason: "", notes: [], admin: false, uiGroup: null },
  ],
};

const RESULT: ApplyResult = {
  snapshotId: "g-1",
  label: "Modus Leistung angewendet",
  cancelled: false,
  changed: 2,
  failed: 1,
  needsAdmin: true,
  relogin: true,
  rows: [
    { id: "a", label: "Energiemodus am Netz", group: "power", result: "changed", reason: "", fromText: "Ausgewogen", toText: "Beste Leistung", needsAdmin: false, relogin: false, uiGroup: null },
    { id: "b", label: "Spotify", group: "startup", result: "changed", reason: "", fromText: "eingeschaltet", toText: "ausgeschaltet", needsAdmin: false, relogin: true, uiGroup: null },
    { id: "c", label: "Schatten unter Fenstern", group: "visual", result: "failed", reason: "Nicht angewendet: Der Wert ist danach nicht wie gewünscht (vermutlich Richtlinie oder Windows-Schutz).", fromText: "an", toText: "aus", needsAdmin: false, relogin: false, uiGroup: null },
    { id: "d", label: "Schnellstart", group: "power", result: "skipped", reason: "Braucht Adminrechte.", fromText: "an", toText: "aus", needsAdmin: true, relogin: false, uiGroup: null },
  ],
};

const HISTORY: HistoryInfo = {
  entries: [
    { id: "1", at: 1796630460, label: "Modus Leistung angewendet", items: 42 },
    { id: "2", at: 1796400000, label: "2 Autostart-Einträge ausgeschaltet", items: 41 },
  ],
  hiddenForeign: 1,
  notice: null,
};

const STARTUP: StartupEntry[] = [
  { id: "s1", name: "OneDrive", command: '"C:\\Users\\muster\\AppData\\Local\\Microsoft\\OneDrive\\OneDrive.exe" /background', path: "C:\\Users\\muster\\AppData\\Local\\Microsoft\\OneDrive\\OneDrive.exe", publisher: "Microsoft Corporation", source: "hkcu", sourceLabel: "Benutzer", enabled: true, fileMissing: false, protected: null, raw: { k: "unset" } },
  { id: "s2", name: "AltesTool", command: "C:\\Tools\\alt\\helper.exe", path: "C:\\Tools\\alt\\helper.exe", publisher: null, source: "hkcu", sourceLabel: "Benutzer", enabled: false, fileMissing: true, protected: null, raw: { k: "raw", v: "" } },
  { id: "s3", name: "SecurityHealth", command: "%windir%\\system32\\SecurityHealthSystray.exe", path: "C:\\Windows\\system32\\SecurityHealthSystray.exe", publisher: "Microsoft Corporation", source: "hklm", sourceLabel: "Alle Benutzer", enabled: true, fileMissing: false, protected: "Windows-Komponente (Windows-Sicherheit) – nicht ändern.", raw: { k: "unset" } },
  { id: "s4", name: "Adobe Acrobat Synchronizer", command: "x", path: "C:\\Program Files (x86)\\Adobe\\Acrobat DC\\Acrobat\\AdobeCollabSync.exe", publisher: "Adobe Inc.", source: "hklm32", sourceLabel: "Alle Benutzer (32-Bit)", enabled: true, fileMissing: false, protected: null, raw: { k: "unset" } },
];

const stState = (id: string, avail: "ok" | "admin" | "readonly") => ({
  id,
  group: "startup" as const,
  label: id,
  help: "",
  kind: "toggle" as const,
  value: null,
  effective: null,
  avail,
  why: avail === "admin" ? "Nur mit Adminrechten" : "",
  admin: avail === "admin",
  relogin: true,
  win11Only: false,
  unsettable: true,
  options: [],
  uiGroup: null,
});

const sheet = (content: HTMLElement, ic: "gauge" | "refresh" = "gauge") => h("div", { class: "sheet sheet-wide perf-sheet gallery-sheet" }, h("div", { class: "sheet-icon ic-dark" }, icon(ic)), h("div", { class: "sheet-main" }, content));

export function perfGallery(section: Section): HTMLElement[] {
  const toast = () => status("Galerie: nur vorgemerkt, nichts geändert");
  const timeouts = [300, 600, 900].map((t) => ({ value: { k: "num" as const, v: t }, label: `${t / 60} Min` }));
  return [
    section("LEISTUNG: MODUS-SCHALTER", modeBody(MODES, "balanced", "performance", toast), modeBody(MODES, null, null, toast)),
    section(
      "LEISTUNG: EINSTELLUNGS-ZEILEN",
      settingRow(row({}), { onChange: toast }),
      settingRow(row({ label: "Transparenzeffekte", unset: true }), { onChange: toast }),
      settingRow(row({}), { pending: B(false), onChange: toast }),
      settingRow(row({ label: "Bildschirm ausschalten nach (Netz)", kind: "minutes", value: { k: "num", v: 600 }, options: timeouts, group: "power" }), { pending: { k: "num", v: 300 }, onChange: toast }),
      settingRow(row({ label: "Vorgeschlagene Inhalte in den Einstellungen", avail: "policy", why: "Durch Richtlinie festgelegt – Sys-Conf ändert das nicht." }), { onChange: toast }),
      settingRow(row({ label: "Schnellstart", avail: "admin", admin: true }), { onChange: toast }),
      settingRow(row({ label: "Spielmodus", avail: "missing", win11Only: true }), { onChange: toast }),
      settingRow(row({ label: "Energiemodus am Netz", kind: "mode", value: null, avail: "unreadable", why: "Fehler 5", group: "power" }), { onChange: toast }),
      settingRow(row({ label: "Bildschirmschriftarten glätten", kind: "info", avail: "readonly" }), {}),
      h("div", { class: "dim small" }, "„nicht änderbar“ zeigt erst das Ergebnis nach dem Anwenden (Zurücklesen), siehe unten."),
    ),
    section("LEISTUNG: VORGEMERKTE ÄNDERUNGEN", pendingBar("3 Änderungen vorgemerkt", toast, toast)),
    section("LEISTUNG: ANWENDEN-SHEET", sheet(h("div", {}, h("div", { class: "sheet-title" }, "Das wird geändert"), planPreview(PLAN)))),
    section("LEISTUNG: ERGEBNIS (TEILERFOLG)", sheet(h("div", {}, h("div", { class: "sheet-title" }, RESULT.label), resultView(RESULT)))),
    section("LEISTUNG: VERLAUF", sheet(h("div", {}, h("div", { class: "sheet-title" }, "Verlauf"), historyContent(HISTORY, toast)), "refresh")),
    section(
      "LEISTUNG: AUTOSTART-TABELLE",
      startupBody(STARTUP, [stState("s1", "ok"), stState("s2", "ok"), stState("s3", "readonly"), stState("s4", "admin")], [], { pending: new Map([["s1", B(false)]]), admin: false, onToggle: toast, onTaskmgr: toast, onRestartAdmin: toast }),
    ),
    section("LEISTUNG: ABWEICHUNG ERKANNT", driftNotice([{ id: "a", label: "Transparenzeffekte", expected: "aus", now: "an" }, { id: "b", label: "Spotify", expected: "ausgeschaltet", now: "eingeschaltet" }])),
  ];
}
