// Tests der Etappe 6 (Design und Layout): Statusmeldungen beim Modulwechsel, Zeitlimit der
// Laufwerks-Gesundheit … – npm test
import { acceptMsg, APP_OWNER, keepOnSwitch } from "../src/statusmsg.ts";
import { HEALTH_TIMEOUT_MS, TIMEOUT_TEXT, withTimeout } from "../src/infoutil.ts";

const eq = (a: unknown, b: unknown, msg: string) => {
  const A = JSON.stringify(a);
  const B = JSON.stringify(b);
  if (A !== B) { console.log("FAIL", msg, A, "!=", B); process.exitCode = 1; }
  else console.log("ok  ", msg);
};

// ---- Statusleiste: Meldungen gehören zu ihrem Modul ---------------------------------------
{
  const m = acceptMsg("Modus „Ausgewogen“ vorgemerkt", "info", undefined, "power");
  eq(m?.owner, "power", "ohne Angabe gehört die Meldung dem offenen Modul");
  eq(keepOnSwitch(m, "infos"), false, "Wechsel Leistung → Infos: Meldung verschwindet");
  eq(keepOnSwitch(m, "setup"), false, "Wechsel Leistung → Einrichten: Meldung verschwindet");
  eq(keepOnSwitch(m, "power"), true, "gleiches Modul: Meldung bleibt");
  eq(acceptMsg("Prüfung fertig", "ok", "checks", "infos"), null, "verspätete Meldung eines anderen Moduls wird verworfen");
  eq(acceptMsg("Prüfung fertig", "ok", "checks", "checks")?.owner, "checks", "eigenes Modul offen: Meldung erscheint");
  const app = acceptMsg("config.json war defekt", "error", APP_OWNER, "overview");
  eq(app?.owner, APP_OWNER, "App-Meldung angenommen");
  eq(keepOnSwitch(app, "infos"), true, "App-Meldung bleibt beim Modulwechsel");
  eq(keepOnSwitch(null, "infos"), false, "keine Meldung → nichts zu behalten");
  eq(keepOnSwitch(acceptMsg("x", "info", undefined, null), "infos"), false, "Meldung ohne Modul verschwindet beim Wechsel");
}

// ---- Laufwerks-Gesundheit: „wird geprüft …“ endet immer ---------------------------------
{
  eq(HEALTH_TIMEOUT_MS > 20_000, true, "Frontend-Zeitlimit liegt über dem PowerShell-Limit (20 s)");
  const never = new Promise<string>(() => {});
  const t0 = Date.now();
  const r = await withTimeout(never, 30).then(() => "ok", (e) => String(e));
  eq(r, TIMEOUT_TEXT, "hängende Abfrage endet mit Zeitüberschreitung");
  eq(Date.now() - t0 < 1000, true, "… und zwar nach dem Zeitlimit");
  eq(await withTimeout(Promise.resolve(7), 1000), 7, "schnelle Antwort kommt durch");
  eq(await withTimeout(Promise.reject("kaputt"), 1000).catch((e) => e), "kaputt", "Fehler kommt unverändert durch");
}
