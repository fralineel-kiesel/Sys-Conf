// Reine Formatier-Helfer (ohne DOM) – von Node getestet (scripts/format.test.ts).

/** Bis zu dieser Länge gilt ein Wert ohne Leerzeichen als „kurz“ und bricht nie um
 *  (IPv4 max. 15, IPv4 mit Präfix 18, MAC 17, Seriennummern, Hostnamen). */
export const SHORT_VALUE_MAX = 24;

/** Kurzer Wert = keine Leerzeichen und höchstens SHORT_VALUE_MAX Zeichen. Er soll nie
 *  mitten im Wert umbrechen (sonst steht z. B. „192.168.1.4“ / „2“ auf zwei Zeilen). */
export function isShortValue(text: string): boolean {
  return text.length <= SHORT_VALUE_MAX && !/\s/.test(text);
}

/**
 * Langen Wert ohne Leerzeichen in Stücke teilen, nach denen umgebrochen werden darf:
 * nach „:“ (IPv6), „\“ und „/“ (Pfade) und „.“ (lange Hostnamen). Die View setzt
 * zwischen die Stücke ein <wbr>. Kurze Werte und Text mit Leerzeichen bleiben ganz.
 */
export function breakParts(text: string): string[] {
  if (isShortValue(text) || /\s/.test(text)) return [text];
  return text.split(/(?<=[:\\/.])/);
}
