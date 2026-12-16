// Mock der drei Reparaturen (Etappe 7) – führt nichts aus, liefert nur Vorschau, Fortschritt und Ergebnis.
//   ?repair=temp-empty   keine alten Temp-Dateien, Papierkorb leer
//   ?repair=fw-policy    Firewall per Richtlinie verwaltet → kein Knopf
//   ?repair=fw-third     Fremd-Firewall aktiv → kein Knopf
//   ?repair=fw-fail      Einschalten wird nicht übernommen (Zurücklesen „aus“)
//   ?repair=dism-fail    DISM findet keine Quelldateien (0x800F081F), SFC läuft trotzdem
//   ?repair=slow         DISM/SFC langsam (Abbrechen zwischen den Schritten ausprobieren)
//   Firewall-Befund: ?checks=bad → „aus“; nach der Mock-Reparatur meldet die Prüfung „an“.
//   ?account=other       Sys-Conf läuft unter einem anderen Konto; ?admin=1 Adminrechte
import { events } from "./events";
import type { FwPlan, FwResult, SysfilesResult, TempPreview, TempResult } from "./repairutil";

const params = new URLSearchParams(location.search);
const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));
const mode = () => params.get("repair") ?? "";
const admin = () => params.get("admin") === "1";

let fwFixed = false;
/** Für mock-checks: Ist die Firewall nach der Mock-Reparatur an? */
export function mockFirewallRepaired(): boolean {
  return fwFixed;
}

export async function repairTempScan(): Promise<TempPreview> {
  await delay(500);
  const empty = mode() === "temp-empty";
  const other = params.get("account") === "other";
  const roots: TempPreview["roots"] = [
    { id: "user", label: `Temp-Ordner des Kontos ${other ? "PC-042\\admin" : "PC-042\\muster"}`, path: `C:\\Users\\${other ? "admin" : "muster"}\\AppData\\Local\\Temp`, count: empty ? { files: 0, bytes: 0, truncated: false } : { files: 1834, bytes: 2_473_000_000, truncated: false } },
  ];
  if (admin()) roots.push({ id: "system", label: "Temp-Ordner von Windows", path: "C:\\Windows\\Temp", count: empty ? { files: 0, bytes: 0, truncated: false } : { files: 212, bytes: 318_000_000, truncated: false } });
  return { roots, recycle: { bytes: empty ? 0 : 734_000_000, items: empty ? 0 : 57 }, account: other ? "PC-042\\admin" : "PC-042\\muster", otherAccount: other, admin: admin() };
}

export async function repairTempRun(ack: boolean, recycle: boolean): Promise<TempResult> {
  if (!ack) throw "Bitte zuerst bestätigen, dass die Dateien endgültig gelöscht werden.";
  await delay(1200);
  const files = admin() ? 2021 : 1809;
  const bytes = admin() ? 2_760_000_000 : 2_441_000_000;
  const rb = recycle ? { Ok: 734_000_000 } : null;
  return {
    deleted: { files, bytes, skipped: 25 },
    recycle: rb,
    message: `${admin() ? "2'021" : "1'809"} Dateien gelöscht (${admin() ? "2.6" : "2.3"} GB). 25 übersprungen (in Gebrauch oder geschützt).${recycle ? " Papierkorb geleert (700.0 MB)." : ""}`,
  };
}

export async function repairFirewallPreview(): Promise<FwPlan> {
  await delay(300);
  const m = mode();
  const profiles: FwPlan["profiles"] = [
    { profile: "domain", label: "Domänennetzwerk", state: "on" },
    { profile: "private", label: "Privates Netzwerk", state: fwFixed ? "on" : "off" },
    { profile: "public", label: "Öffentliches Netzwerk", state: fwFixed ? "on" : "off" },
  ];
  if (m === "fw-policy") return { offer: false, enable: [], reason: "Die Firewall wird per Richtlinie verwaltet (z. B. von der Firma). Sys-Conf ändert daran nichts – bitte die IT fragen.", needsAdmin: false, profiles };
  if (m === "fw-third")
    return {
      offer: false,
      enable: [],
      reason: "Eine andere Firewall ist eingeschaltet (Sophos Endpoint Firewall). Sys-Conf schaltet die Windows-Firewall dann nicht ein – zwei Firewalls können sich stören. Die andere Firewall in ihrem eigenen Programm prüfen.",
      needsAdmin: false,
      profiles,
    };
  if (fwFixed) return { offer: false, enable: [], reason: "Die Windows-Firewall ist für alle Netzwerke eingeschaltet – nichts zu tun.", needsAdmin: false, profiles };
  return { offer: true, enable: ["private", "public"], reason: null, needsAdmin: !admin(), profiles };
}

export async function repairFirewallRun(): Promise<FwResult> {
  if (!admin()) throw "Die Firewall lässt sich nur mit Adminrechten einschalten.";
  await delay(700);
  if (mode() === "fw-fail")
    return {
      rows: [
        { label: "Privates Netzwerk", ok: false, detail: "nicht angewendet – Windows meldet weiterhin „aus“ (vermutlich Richtlinie oder anderer Schutz)" },
        { label: "Öffentliches Netzwerk", ok: false, detail: "nicht angewendet – Windows meldet weiterhin „aus“ (vermutlich Richtlinie oder anderer Schutz)" },
      ],
      message: "0 von 2 Profilen eingeschaltet.",
    };
  fwFixed = true;
  return {
    rows: [
      { label: "Privates Netzwerk", ok: true, detail: "eingeschaltet" },
      { label: "Öffentliches Netzwerk", ok: true, detail: "eingeschaltet" },
    ],
    message: "Die Windows-Firewall ist jetzt für alle Netzwerke eingeschaltet.",
  };
}

let sysCancel = false;
const DISM_OUT = ["", "Tool zur Abbildverwaltung für die Bereitstellung", "Version: 10.0.26100.1", "", "Abbildversion: 10.0.26100.2605", ""];
const SFC_OUT = ["", "Die Systemüberprüfung wird gestartet. Dieser Vorgang kann einige Zeit dauern.", "", "Die Überprüfung der Systemdateien wird gestartet."];

export async function repairSysfilesRun(): Promise<SysfilesResult> {
  if (!admin()) throw "DISM und SFC brauchen Adminrechte.";
  sysCancel = false;
  const slow = mode() === "slow" ? 4 : 1;
  const emit = (phase: "dism" | "sfc", text: string) => events.repairOutput.emit({ phase, text });
  emit("dism", DISM_OUT.join("\r\n") + "\r\n");
  for (let p = 0; p <= 100; p += 10) {
    await delay(150 * slow);
    emit("dism", `\r[${"=".repeat(p / 4).padEnd(25, " ")}${p}.0%${" ".repeat(10)}]`);
  }
  const fail = mode() === "dism-fail";
  emit("dism", fail ? "\r\nFehler: 0x800f081f\r\n\r\nDie Quelldateien wurden nicht gefunden.\r\n" : "\r\nDer Wiederherstellungsvorgang wurde erfolgreich abgeschlossen.\r\nDer Vorgang wurde erfolgreich beendet.\r\n");
  const dism = fail
    ? { kind: "failed" as const, code: 0x800f081f, message: "DISM: Die Quelldateien wurden nicht gefunden (0x800F081F). Meist fehlt die Internetverbindung, oder Windows Update ist gesperrt (z. B. von der Firma)." }
    : { kind: "ok" as const, code: 0, message: "DISM: Der Komponentenspeicher wurde geprüft und, falls nötig, repariert." };
  if (sysCancel) return { dism, sfc: null, cancelled: true, message: "Nach DISM abgebrochen – SFC wurde nicht gestartet." };
  emit("sfc", SFC_OUT.join("\r\n") + "\r\n");
  for (let p = 0; p <= 100; p += 20) {
    await delay(200 * slow);
    emit("sfc", `\rÜberprüfung ${p} % abgeschlossen.`);
  }
  emit("sfc", "\r\n\r\nDer Windows-Ressourcenschutz hat keine Integritätsverletzungen gefunden.\r\n");
  return {
    dism,
    sfc: { kind: "done", code: 0, message: "SFC: Abgeschlossen (Code 0). Das Ergebnis steht in der Ausgabe; Details in %SystemRoot%\\Logs\\CBS\\CBS.log." },
    cancelled: false,
    message: "DISM und SFC sind abgeschlossen. Ein Neustart schadet nicht, wenn Dateien ersetzt wurden.",
  };
}

export async function repairSysfilesCancel(): Promise<void> {
  sysCancel = true;
}

export async function repairQuit(): Promise<void> {
  console.info("[Mock] Sys-Conf würde sich jetzt beenden (DISM/SFC liefen unsichtbar weiter).");
}
