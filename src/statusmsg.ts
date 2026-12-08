// Regeln für die Rückmeldung in der Statusleiste (rein + getestet, scripts/statusmsg.test.ts).
//
// Eine Meldung gehört zu dem Modul, in dem sie entstanden ist, und verschwindet beim
// Modulwechsel (sonst stand z. B. „Modus ‚Ausgewogen‘ vorgemerkt …“ aus Leistung noch in
// Infos und Einrichten). Ausnahme: Meldungen der ganzen App (`APP_OWNER`, z. B. „config.json
// war defekt“ beim Start) bleiben stehen, bis eine neue kommt.
//
// Meldet ein Modul etwas, nachdem man es schon verlassen hat (z. B. „Prüfung fertig“, während man
// in Infos ist), wird die Meldung nicht angezeigt – das Modul zeigt den Stand beim Zurückwechseln selbst.

/** Besitzer „ganze App“: Meldung bleibt beim Modulwechsel stehen. */
export const APP_OWNER = "app";

export interface StatusMsg {
  text: string;
  kind: string;
  /** Modul-ID, APP_OWNER oder null (= Modul unbekannt → wie ein Modul behandeln, das gleich wechselt) */
  owner: string | null;
}

/**
 * Soll eine neue Meldung angezeigt werden? `owner` = ausdrücklich angegebener Besitzer
 * (undefined = das gerade offene Modul), `current` = offenes Modul.
 * Gibt die anzuzeigende Meldung zurück oder null (verwerfen).
 */
export function acceptMsg(text: string, kind: string, owner: string | undefined, current: string | null): StatusMsg | null {
  const o = owner ?? current;
  if (o !== APP_OWNER && owner !== undefined && owner !== current) return null;
  return { text, kind, owner: o };
}

/** Bleibt die angezeigte Meldung stehen, wenn das Modul `next` geöffnet wird? */
export function keepOnSwitch(msg: StatusMsg | null, next: string | null): boolean {
  if (!msg) return false;
  return msg.owner === APP_OWNER || (msg.owner !== null && msg.owner === next);
}
