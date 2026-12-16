// Mock für das Modul Checks (nur im Browser, `npm run dev`).
//   ?checks=none|healthy|mixed|bad|noadmin|running   (Standard mixed)
//     none     noch nie geprüft (kein gespeichertes Ergebnis)
//     healthy  alles in Ordnung
//     mixed    ein paar Hinweise, ein Problem, eine Prüfung nicht prüfbar
//     bad      viele Probleme
//     noadmin  ohne Adminrechte (BitLocker/SMART „nur mit Adminrechten“)
//     running  Prüfung startet beim Öffnen der Seite sofort
//   ?cooling=idle|running|good|warm|limit|blocked   (Standard idle)
//   ?win11=ready|no|unknown   Ergebnis der Windows-11-Bereitschaft (Standard: Win 10 → no, Win 11 → ready)
//   ?ac=0     auf Akku (Warnung im Start-Dialog des Kühlungs-Checks)
//   ?win=10 · ?admin=1 · ?pawnio=… wie gewohnt
import type { CheckRun, CheckStatus, CoolingAvailability, CoolingResult, CoolingSample, CoolingState, Finding, JobInfo, LastResult } from "./checktypes";
import { mockPawnioState } from "./mock-pawnio";
import { mockFirewallRepaired } from "./mock-repair";

const params = new URLSearchParams(location.search);
const scenario = params.get("checks") ?? "mixed";
const coolingMode = params.get("cooling") ?? "idle";
const isWin10 = params.get("win") === "10";
const admin = params.get("admin") === "1" && scenario !== "noadmin";
const win11 = params.get("win11") ?? (isWin10 ? "no" : "ready");
/** Kühlungs-Check: Intel = TjMax 100 − 2, AMD = 98 °C (wie checks/cooling.rs) */
const intel = params.get("temps") !== "amd";
const LIMIT = 98;
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

const JOBS: JobInfo[] = [
  { id: "disk-health", group: "hardware", title: "Laufwerks-Gesundheit" },
  { id: "disk-temp", group: "hardware", title: "Laufwerks-Temperatur" },
  { id: "free-space", group: "hardware", title: "Freier Platz Systemlaufwerk" },
  { id: "battery", group: "hardware", title: "Akku" },
  { id: "memory", group: "hardware", title: "Arbeitsspeicher" },
  { id: "win-support", group: "windows", title: "Windows-Version unterstützt" },
  { id: "win-update", group: "windows", title: "Letztes Windows-Update" },
  { id: "reboot", group: "windows", title: "Neustart ausstehend" },
  { id: "uptime", group: "windows", title: "Laufzeit seit dem letzten Start" },
  { id: "activation", group: "windows", title: "Aktivierung" },
  { id: "devices", group: "windows", title: "Geräte-Manager" },
  { id: "gpu-driver", group: "windows", title: "Grafiktreiber" },
  { id: "crashes", group: "windows", title: "Abstürze (30 Tage)" },
  { id: "antivirus", group: "security", title: "Virenschutz" },
  { id: "firewall", group: "security", title: "Firewall" },
  { id: "bitlocker", group: "security", title: "Verschlüsselung Systemlaufwerk" },
  { id: "secure-boot", group: "security", title: "Secure Boot" },
  { id: "tpm", group: "security", title: "TPM" },
  { id: "win11", group: "win11", title: "Windows-11-Bereitschaft" },
];

const IT = "Auf Firmengeräten zuerst mit der IT abklären.";

function f(id: string, group: Finding["group"], title: string, status: CheckStatus, value: string, explain: string, extra: Partial<Finding> = {}): Finding {
  return { id, group, title, status, value, explain, steps: [], open: null, admin: false, details: [], ...extra };
}

function adminOnly(id: string, group: Finding["group"], title: string): Finding {
  return f(id, group, title, "unknown", "nur mit Adminrechten", "Diese Prüfung braucht Administratorrechte.", { admin: true });
}

/** Ergebnisse pro Prüfung je nach Szenario. */
function findingsFor(id: string): Finding[] {
  const bad = scenario === "bad";
  const mixed = scenario === "mixed" || scenario === "running" || scenario === "none";
  switch (id) {
    case "disk-health":
      if (scenario === "noadmin")
        return [f("disk-health-0", "hardware", "Laufwerks-Gesundheit: Samsung SSD 870 EVO 500GB", "unknown", "nur mit Adminrechten", "Die SMART-Werte von SATA-Laufwerken lassen sich nur mit Administratorrechten lesen.", { admin: true })];
      if (bad)
        return [
          f("disk-health-0", "hardware", "Laufwerks-Gesundheit: Samsung SSD 970 EVO Plus 1TB", "problem", "Reserve unter dem Grenzwert", "Die SSD hat ihre Ersatzblöcke fast aufgebraucht – sie kann bald ausfallen.", {
            steps: ["Wichtige Daten sofort sichern.", "Ersatz-SSD planen und das Laufwerk tauschen lassen.", IT],
            details: ["Reserve 4 % (Grenzwert 10 %)", "Abnutzung 97 %", "Medienfehler 12"],
          }),
        ];
      return [f("disk-health-0", "hardware", "Laufwerks-Gesundheit: Samsung SSD 970 EVO Plus 1TB", "good", "unauffällig, Abnutzung 6 %", "Die SMART-Werte des Laufwerks zeigen keine Auffälligkeiten.")];
    case "disk-temp":
      return [
        f("disk-temp-0", "hardware", "Laufwerks-Temperatur: Samsung SSD 970 EVO Plus 1TB", bad ? "hint" : "good", bad ? "71 °C" : "38 °C", bad ? "Das Laufwerk ist warm (Hinweis ab 65 °C, Problem ab 75 °C)." : "Die Temperatur ist im normalen Bereich (Hinweis ab 65 °C).", {
          steps: bad ? ["Lüftungsschlitze frei halten, Gerät auf harte Unterlage stellen.", "Bei Desktops: Luftstrom im Gehäuse prüfen."] : [],
        }),
      ];
    case "free-space":
      if (mixed || bad)
        return [
          f("free-space", "hardware", "Freier Platz Systemlaufwerk", bad ? "problem" : "hint", bad ? "C: 7.8 GB frei von 237.9 GB (3 %)" : "C: 21.4 GB frei von 237.9 GB (9 %)", bad ? "Fast voll – Updates scheitern und Windows wird langsam." : "Wird knapp – Windows braucht Platz für Updates und Auslagerung.", {
            steps: ["Speicheroptimierung öffnen und temporäre Dateien löschen.", "Downloads-Ordner und Papierkorb aufräumen.", "Grosse, ungenutzte Programme deinstallieren."],
            open: "storagesense",
          }),
        ];
      return [f("free-space", "hardware", "Freier Platz Systemlaufwerk", "good", "C: 148.2 GB frei von 475.8 GB (31 %)", "Genug Platz für Updates und Auslagerung.")];
    case "battery":
      if (params.get("info") === "desktop" || params.get("info") === "minipc" || params.get("battery") === "none") return [];
      if (mixed || bad)
        return [
          f("battery", "hardware", "Akku", bad ? "problem" : "hint", bad ? "48 % der Originalkapazität" : "72 % der Originalkapazität", bad ? "Der Akku hat stark nachgelassen – das Gerät hält kaum noch ohne Netzteil durch." : "Der Akku hat merklich nachgelassen.", {
            steps: ["Akku-Tausch mit der IT bzw. dem Hersteller abklären.", "Bis dahin möglichst am Netzteil arbeiten."],
          }),
        ];
      return [f("battery", "hardware", "Akku", "good", "91 % der Originalkapazität", "Der Akku hat noch den grössten Teil seiner ursprünglichen Kapazität.")];
    case "memory":
      if (bad)
        return [
          f("memory", "hardware", "Arbeitsspeicher", "hint", "4 GB, 93 % belegt", "Wenig Arbeitsspeicher – mit Browser und Teams wird es eng (Momentaufnahme).", {
            steps: ["Im Task-Manager nachsehen, welche Programme viel Speicher brauchen.", "Aufrüsten prüfen (nur wenn der Speicher nicht fest verbaut ist)."],
            open: "taskmgr",
          }),
        ];
      return [f("memory", "hardware", "Arbeitsspeicher", "good", "16 GB, 47 % belegt", "Genug Arbeitsspeicher für Büroarbeit, die Auslastung ist im Rahmen (Momentaufnahme).")];
    case "win-support":
      if (isWin10)
        return [
          f("win-support", "windows", "Windows-Version unterstützt", bad ? "problem" : "hint", bad ? "Windows 10 22H2 – Support beendet" : "Windows 10 22H2 – Support beendet, letzte Sicherheitsupdates vor 23 Tagen", bad
            ? "Seit dem 14.10.2025 bekommt Windows 10 keine Sicherheitsupdates mehr, und das letzte Update ist über 45 Tage alt."
            : "Microsoft hat den Support am 14.10.2025 beendet. Das Gerät bekam trotzdem kürzlich Updates – vermutlich über das ESU-Programm (bis höchstens 12.10.2027).", {
            steps: ["Umstieg auf Windows 11 planen (siehe Windows-11-Bereitschaft).", "Falls das nicht geht: ESU-Programm prüfen.", IT],
            open: "windowsupdate",
          }),
        ];
      return [f("win-support", "windows", "Windows-Version unterstützt", "good", "Windows 11 25H2 – unterstützt bis 12.10.2027", "Laut Tabelle (Stand Dezember 2026) bekommt diese Version noch Sicherheitsupdates.")];
    case "win-update":
      // Unter Windows 10 (mixed) passt das zur Meldung „letzte Sicherheitsupdates vor 23 Tagen“
      if (mixed && isWin10) return [f("win-update", "windows", "Letztes Windows-Update", "good", "vor 23 Tagen (10.11.2026)", "Windows ist auf einem aktuellen Stand. Gezählt werden nur kumulative Updates.", { open: "updatehistory" })];
      if (mixed || bad)
        return [
          f("win-update", "windows", "Letztes Windows-Update", bad ? "problem" : "hint", bad ? "vor 134 Tagen (21.07.2026)" : "vor 52 Tagen (12.10.2026)", "Das letzte kumulative Update ist schon länger her – Sicherheitslücken bleiben offen.", {
            steps: ["Windows Update öffnen und nach Updates suchen.", "Nach der Installation neu starten.", IT],
            open: "windowsupdate",
          }),
        ];
      return [f("win-update", "windows", "Letztes Windows-Update", "good", "vor 9 Tagen (24.11.2026)", "Windows ist auf einem aktuellen Stand. Gezählt werden nur kumulative Updates.", { open: "updatehistory" })];
    case "reboot":
      if (mixed) return [f("reboot", "windows", "Neustart ausstehend", "hint", "ja (Windows Update)", "Installierte Updates werden erst nach einem Neustart wirksam.", { steps: ["Arbeit speichern und neu starten (Start → Ein/Aus → Neu starten)."] })];
      return [f("reboot", "windows", "Neustart ausstehend", "good", "nein", "Windows wartet auf keinen Neustart.")];
    case "uptime":
      if (bad)
        return [
          f("uptime", "windows", "Laufzeit seit dem letzten Start", "hint", "23 Tage", "Lange ohne Neustart: Updates bleiben liegen, Speicher und Treiber werden träge. „Herunterfahren“ zählt hier nicht als Neustart (Schnellstart).", {
            steps: ["Start → Ein/Aus → „Neu starten“ wählen (nicht „Herunterfahren“)."],
          }),
        ];
      return [f("uptime", "windows", "Laufzeit seit dem letzten Start", "good", "2 Tage", "Das Gerät wurde vor Kurzem neu gestartet.")];
    case "activation":
      if (bad) return [f("activation", "windows", "Aktivierung", "hint", "nicht aktiviert", "Ohne Aktivierung sind Einstellungen eingeschränkt und Windows erinnert dauernd daran.", { steps: ["Aktivierung in den Einstellungen öffnen.", IT], open: "activation" })];
      return [f("activation", "windows", "Aktivierung", "good", "aktiviert", "Windows ist aktiviert.")];
    case "devices":
      if (bad || mixed)
        return [
          f("devices", "windows", "Geräte-Manager", bad ? "problem" : "hint", bad ? "3 Geräte mit Fehler" : "1 Gerät ohne Treiber", bad ? "Mehrere Geräte funktionieren nicht richtig." : "Ein Gerät hat keinen Treiber und funktioniert deshalb nicht.", {
            steps: ["Geräte-Manager öffnen und das Gerät ansehen.", "Treiber beim Hersteller des Geräts herunterladen (nicht über Treiber-Tools).", IT],
            open: "devmgmt",
            details: bad
              ? ["PCI-Gerät – kein Treiber installiert (Code 28)", "Intel(R) Wireless Bluetooth(R) – startet nicht (Code 10)", "USB-Massenspeicher – Treiber beschädigt (Code 39)"]
              : ["PCI-Gerät – kein Treiber installiert (Code 28)"],
          }),
        ];
      return [f("devices", "windows", "Geräte-Manager", "good", "keine Fehler", "Alle Geräte funktionieren. 1 Gerät ist absichtlich deaktiviert.", { details: ["Realtek Audio – deaktiviert (Code 22)"] })];
    case "gpu-driver":
      if (bad)
        return [
          f("gpu-driver", "windows", "Grafiktreiber", "problem", "Microsoft Basic Display Adapter", "Es läuft nur der Notfall-Treiber von Windows – kein Videobeschleuniger, oft falsche Auflösung.", {
            steps: ["Grafiktreiber beim Gerätehersteller (Lenovo, HP, Dell …) oder bei Intel/AMD herunterladen.", IT],
            open: "devmgmt",
          }),
        ];
      return [f("gpu-driver", "windows", "Grafiktreiber", "good", "Herstellertreiber aktiv", "Grafik: Intel(R) UHD Graphics 620.")];
    case "crashes":
      if (bad)
        return [
          f("crashes", "windows", "Abstürze (30 Tage)", "problem", "4 unerwartete Abbrüche", "Windows wurde mehrmals unerwartet beendet. Ein hartes Ausschalten (Knopf lange drücken) sieht gleich aus.", {
            steps: ["In der Ereignisanzeige (System) nach Fehlern um diese Zeitpunkte suchen.", "Treiber und BIOS aktualisieren.", IT],
            open: "eventvwr",
            details: ["28.11.2026, 09:12 – Bluescreen", "21.11.2026, 16:40 – unerwartet aus", "14.11.2026, 11:03 – unerwartet aus", "08.11.2026, 08:55 – Bluescreen"],
          }),
        ];
      return [f("crashes", "windows", "Abstürze (30 Tage)", "good", "keine", "In den letzten 30 Tagen wurde Windows nie unerwartet beendet.")];
    case "antivirus":
      if (bad)
        return [
          f("antivirus", "security", "Virenschutz", "problem", "Microsoft Defender Antivirus – aus", "Der Virenschutz ist ausgeschaltet.", {
            steps: ["Windows-Sicherheit öffnen und den Echtzeitschutz einschalten.", IT],
            open: "virus",
          }),
        ];
      return [f("antivirus", "security", "Virenschutz", "good", "Microsoft Defender Antivirus – an, aktuell", "Der Virenschutz ist eingeschaltet und aktuell.")];
    case "firewall":
      // Etappe 7: ?checks=bad oder ?repair=fw-… → Firewall teilweise aus (bis zur Mock-Reparatur)
      if ((bad || (params.get("repair") ?? "").startsWith("fw")) && !mockFirewallRepaired())
        return [
          f("firewall", "security", "Firewall", bad ? "problem" : "hint", bad ? "aus" : "eingeschränkt", bad ? "Die Firewall ist ausgeschaltet – das Gerät ist im Netzwerk ungeschützt." : "Die Firewall ist nicht für alle Netzwerke aktiv.", {
            steps: ["Windows-Sicherheit → Firewall & Netzwerkschutz öffnen und die Firewall für alle Netzwerke einschalten.", IT],
            open: "firewall",
          }),
        ];
      return [f("firewall", "security", "Firewall", "good", "Windows-Firewall – an", "Die Firewall ist eingeschaltet.")];
    case "bitlocker":
      if (scenario === "noadmin") return [adminOnly("bitlocker", "security", "Verschlüsselung Systemlaufwerk")];
      if (mixed && !admin)
        return [f("bitlocker", "security", "Verschlüsselung Systemlaufwerk", "unknown", "nicht lesbar", "Windows hat den Zustand von BitLocker nicht gemeldet (Zeitlimit).")];
      if (bad)
        return [
          f("bitlocker", "security", "Verschlüsselung Systemlaufwerk", "hint", "C: nicht verschlüsselt", "Bei Verlust oder Diebstahl lassen sich die Daten auslesen.", {
            steps: ["BitLocker in der Systemsteuerung öffnen.", "Wiederherstellungsschlüssel sicher aufbewahren, bevor man verschlüsselt.", IT],
            open: "bitlocker",
          }),
        ];
      return [f("bitlocker", "security", "Verschlüsselung Systemlaufwerk", "good", "verschlüsselt, Schutz an", "Das Systemlaufwerk ist verschlüsselt – bei Verlust oder Diebstahl sind die Daten geschützt.")];
    case "secure-boot":
      if (bad) return [f("secure-boot", "security", "Secure Boot", "hint", "aus", "Secure Boot ist ausgeschaltet – Schadsoftware könnte sich vor Windows einnisten.", { steps: ["Im UEFI-Setup (beim Start F2/Entf) Secure Boot einschalten.", IT], open: "msinfo" })];
      return [f("secure-boot", "security", "Secure Boot", "good", "an", "Secure Boot verhindert, dass beim Start manipulierte Software geladen wird.")];
    case "tpm":
      if (win11 === "no" && isWin10)
        return [
          f("tpm", "security", "TPM", "hint", "nicht gefunden", "Windows findet kein TPM – oft ist es nur im UEFI ausgeschaltet. Ohne TPM 2.0 gibt es kein Windows 11.", {
            steps: ["Im UEFI-Setup Intel PTT bzw. AMD fTPM einschalten.", IT],
            open: "tpm",
          }),
        ];
      return [f("tpm", "security", "TPM", "good", "2.0, bereit", "Das Gerät hat ein TPM 2.0 (Sicherheitschip für Schlüssel, BitLocker und Windows Hello).")];
    case "win11":
      return win11Findings();
  }
  return [];
}

function win11Findings(): Finding[] {
  const no = win11 === "no";
  const unclear = win11 === "unknown";
  const g = "win11" as const;
  const verdict = f(
    "win11-verdict",
    g,
    isWin10 ? "Windows-11-Bereitschaft" : "Hardware-Anforderungen von Windows 11",
    no ? "problem" : unclear ? "hint" : "good",
    no ? "nicht bereit" : unclear ? "unklar" : "bereit",
    no ? "Mindestens eine Anforderung ist nicht erfüllt: TPM 2.0, Prozessor." : unclear ? "Ein Kriterium lässt sich nicht sicher beurteilen: Prozessor." : "Alle geprüften Anforderungen sind erfüllt.",
    no ? { steps: ["Im UEFI-Setup Intel PTT bzw. AMD fTPM einschalten (dann erneut prüfen).", "Ist der Prozessor zu alt: Ersatzgerät planen.", IT] } : {},
  );
  return [
    verdict,
    f("win11-cpu", g, "Prozessor", no ? "problem" : unclear ? "hint" : "good", no ? "Intel Core i5-7300U (7. Generation)" : unclear ? "Intel Pentium Silver N5030" : "Intel Core i5-8250U (8. Generation)", no ? "Windows 11 unterstützt Intel Core erst ab der 8. Generation." : unclear ? "Diese Prozessor-Familie ist nur teilweise freigegeben – bitte in der Liste von Microsoft nachsehen." : "Prozessor ist für Windows 11 freigegeben."),
    f("win11-ram", g, "Arbeitsspeicher", "good", "8 GB", "mindestens 4 GB"),
    f("win11-disk", g, "Systemlaufwerk", "good", "238 GB", "mindestens 64 GB"),
    f("win11-uefi", g, "UEFI mit Secure Boot", "good", "UEFI, Secure Boot an", "Startmodus UEFI und Secure-Boot-fähig"),
    f("win11-tpm", g, "TPM 2.0", no ? "problem" : "good", no ? "nicht gefunden" : "2.0", no ? "Kein TPM gefunden – oft im UEFI als Intel PTT bzw. AMD fTPM abgeschaltet." : "TPM 2.0 vorhanden"),
    f("win11-gpu", g, "Grafik (DirectX 12, WDDM 2.0)", "good", "WDDM 3.1", "Treibermodell WDDM 2.0 oder neuer"),
  ];
}

export async function checksJobs(): Promise<JobInfo[]> {
  await delay(30);
  return JOBS;
}

export async function checksRun(id: string): Promise<Finding[]> {
  // Langsame Prüfungen wie im echten Leben (Laufwerke, Ereignisprotokoll, BitLocker)
  const slow: Record<string, number> = { "disk-health": 1400, "win-update": 1100, crashes: 900, bitlocker: 1600, win11: 700 };
  await delay((slow[id] ?? 250) + Math.random() * 300);
  return findingsFor(id);
}

export async function checksOpen(id: string): Promise<void> {
  await delay(50);
  if (!/^[a-z0-9]+$/.test(id)) throw "Unbekanntes Ziel.";
  console.info(`[Mock] Öffne Windows-Stelle „${id}“`);
}

let saved: CheckRun | null = null;
let savedCooling: CoolingResult | null = null;

function buildSavedRun(): CheckRun {
  const findings = JOBS.flatMap((j) => findingsFor(j.id));
  return { at: Math.floor(Date.now() / 1000) - 3 * 3600, durationSec: 14, admin, findings };
}

if (scenario !== "none" && scenario !== "running") saved = buildSavedRun();
savedCooling = coolingMode === "good" || coolingMode === "warm" || coolingMode === "limit" ? mockCoolingResult(coolingMode) : null;

export async function checksLoadLast(): Promise<LastResult> {
  await delay(40);
  return { checks: saved, cooling: savedCooling };
}

export async function checksSaveLast(run: CheckRun): Promise<void> {
  await delay(20);
  saved = run;
}

let checksAutostarted = false;
export function checksMockAutostart(): boolean {
  if (scenario !== "running" || checksAutostarted) return false;
  checksAutostarted = true;
  return true;
}

// ---- Kühlungs-Check ----------------------------------------------------------------


export function mockCoolingResult(kind: "good" | "warm" | "limit"): CoolingResult {
  const base = { at: Math.floor(Date.now() / 1000) - 600, minutes: 1, vendor: intel ? "intel" : "amd", end: "done" as const, limit: LIMIT, onBattery: false };
  if (kind === "good")
    return {
      ...base,
      status: "good",
      verdict: "Kühlung in Ordnung",
      explain: "Unter Volllast blieb der Prozessor unter 90 °C und hat kaum gedrosselt.",
      steps: [],
      baseline: 44,
      max: 82,
      meanLoad: 78,
      clockStart: 3400,
      clockEnd: 3100,
      afterCooldown: 51,
      throttleShare: intel ? 0 : null,
    };
  if (kind === "warm")
    return {
      ...base,
      status: "hint",
      verdict: "Kühlung am Limit",
      explain: "Der Prozessor wurde unter Last sehr warm und hat zeitweise gedrosselt. Bei dünnen Notebooks ist das oft normal; deutlich mehr als früher spricht für Staub.",
      steps: ["Lüftungsschlitze prüfen und Staub entfernen (Druckluft, Lüfter festhalten).", "Gerät auf eine harte, ebene Unterlage stellen.", "Reinigen oder neue Wärmeleitpaste nur durch die IT bzw. eine Fachperson."],
      baseline: 52,
      max: 94,
      meanLoad: 91,
      clockStart: 3600,
      clockEnd: 2100,
      afterCooldown: 63,
      throttleShare: intel ? 0.22 : null,
    };
  return {
    ...base,
    status: "problem",
    verdict: "Kühlung reicht nicht",
    end: "limit",
    explain: "Der Prozessor hat 10 Sekunden lang seine Temperaturgrenze erreicht – der Test wurde sofort beendet.",
    steps: ["Gerät nicht mehr unter Dauerlast verwenden.", "Lüftungsschlitze prüfen und Staub entfernen.", "Reinigung und neue Wärmeleitpaste durch die IT bzw. eine Fachperson."],
    baseline: 61,
    max: 99,
    meanLoad: 96,
    clockStart: 3400,
    clockEnd: 1300,
    afterCooldown: 74,
    throttleShare: intel ? 0.71 : null,
  };
}

interface MockRun {
  started: number;
  minutes: number;
  samples: CoolingSample[];
  stopped: CoolingResult | null;
  end: number;
}
let run: MockRun | null = null;
// ?ac=0: Gerät läuft auf Akku (Warnung im Start-Dialog)
const onBattery = params.get("ac") === "0";

export async function coolingStatus(): Promise<CoolingAvailability> {
  await delay(40);
  const running = !!run && !run.stopped && Date.now() < run.end;
  if (coolingMode === "blocked" || params.get("temps") === "none") return { available: false, reason: "unsupported", text: "Für diesen Prozessor kann Sys-Conf die Temperatur nicht lesen.", onBattery, running };
  const p = mockPawnioState();
  if (p === "missing") return { available: false, reason: "pawnio", text: "Für den Kühlungs-Check braucht Sys-Conf die CPU-Temperatur – dafür muss PawnIO installiert sein.", onBattery, running };
  if (p === "admin") return { available: false, reason: "admin", text: "Für den Kühlungs-Check muss Sys-Conf als Administrator laufen.", onBattery, running };
  if (p !== "ready") return { available: false, reason: "pawnio", text: "PawnIO ist noch nicht bereit (Neustart oder Treiberfehler).", onBattery, running };
  return { available: true, reason: "ok", text: "", onBattery, running };
}

export async function coolingStart(minutes: number): Promise<void> {
  await delay(60);
  if (![1, 3, 5].includes(minutes)) throw "Ungültige Dauer.";
  if (run && !run.stopped && Date.now() < run.end) throw "Der Kühlungs-Check läuft bereits.";
  const started = Date.now();
  run = { started, minutes, samples: [], stopped: null, end: started + (10 + minutes * 60 + 30) * 1000 };
}

/** Simulierter Verlauf: Ruhe ~45 °C, unter Last Anstieg auf ~85 °C, danach Abkühlen. */
function sampleAt(t: number, minutes: number): CoolingSample {
  const s = t / 1000;
  const loadEnd = 10 + minutes * 60;
  const phase = s < 10 ? "baseline" : s < loadEnd ? "load" : "cooldown";
  let temp = 45;
  if (phase === "load") temp = 45 + 40 * (1 - Math.exp(-(s - 10) / 12));
  if (phase === "cooldown") temp = 55 + 30 * Math.exp(-(s - loadEnd) / 8);
  temp += Math.sin(s * 1.7) * 1.2;
  const clock = phase === "load" ? 3400 - Math.min(500, (s - 10) * 6) : 1800 + Math.sin(s) * 300;
  return { t, phase, temp: Math.round(temp * 10) / 10, clock: Math.round(clock), throttling: intel ? false : null };
}

export async function coolingPoll(since: number): Promise<CoolingState | null> {
  await delay(30);
  if (!run) return null;
  const now = Date.now();
  const total = run.end - run.started;
  const elapsed = Math.min(now, run.stopped ? run.started + (run.samples.at(-1)?.t ?? 0) : now) - run.started;
  if (!run.stopped) {
    while (run.samples.length * 1000 <= Math.min(elapsed, total)) run.samples.push(sampleAt(run.samples.length * 1000, run.minutes));
    if (now >= run.end) {
      run.stopped = { ...mockCoolingResult("good"), at: Math.floor(now / 1000), minutes: run.minutes };
      savedCooling = run.stopped;
    }
  }
  const last = run.samples.at(-1);
  return {
    running: !run.stopped,
    phase: run.stopped ? null : (last?.phase ?? "baseline"),
    minutes: run.minutes,
    elapsed: Math.min(elapsed, total),
    total,
    limit: LIMIT,
    vendor: intel ? "intel" : "amd",
    onBattery,
    samples: run.samples.slice(since),
    result: run.stopped,
  };
}

export async function coolingStop(reason: "user" | "hidden" | "closing"): Promise<void> {
  await delay(20);
  if (!run || run.stopped) return;
  const end = reason === "user" ? "user" : reason === "hidden" ? "hidden" : "closing";
  // Abgebrochen = nicht bewertet, nicht gespeichert (wie das Backend)
  run.stopped = { ...mockCoolingResult("good"), status: "unknown", verdict: "nicht bewertet", explain: "Abgebrochen – nicht bewertet.", steps: [], end, minutes: run.minutes };
}

/** Für ?cooling=running: beim Öffnen sofort einen Lauf simulieren. */
let autostarted = false;
export function mockCoolingAutostart(): boolean {
  if (coolingMode !== "running" || autostarted) return false;
  autostarted = true;
  return true;
}
