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
 * zwischen die Stücke ein <wbr>. Kurze Werte und Text mit Leerzeichen bleiben ganz –
 * ausser mit `force` (z. B. Versionsnummern in schmalen Tabellenspalten).
 */
export function breakParts(text: string, force = false): string[] {
  if ((!force && isShortValue(text)) || /\s/.test(text)) return [text];
  return text.split(/(?<=[:\\/.])/);
}

// ---------------------------------------------------------------------------
// Schweizer Formate (de-CH): 1'234.5 · 02.12.2026 · 14:30
// Bewusst selbst gebaut statt Intl: Intl liefert für de-CH je nach ICU-Version das
// typografische ’ (U+2019) – im Bericht und in Tickets soll es ein einfaches ' sein.
// ---------------------------------------------------------------------------

/** Zahl mit Tausendertrenner ' und Dezimalpunkt: 1234567.8 → "1'234'567.8" */
export function fmtNumber(n: number, decimals = 0): string {
  if (!Number.isFinite(n)) return "–";
  const fixed = Math.abs(n).toFixed(decimals);
  const [int, frac] = fixed.split(".");
  const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, "'");
  const sign = n < 0 && Number(fixed) !== 0 ? "-" : "";
  return sign + grouped + (frac ? `.${frac}` : "");
}

const UNITS = ["Bytes", "KB", "MB", "GB", "TB", "PB"];

/** Bytes → "476 GB", "15.7 GB", "512 MB" (1024er-Schritte wie im Explorer).
 *  Eine Nachkommastelle unter 100, sonst ganze Zahlen. */
export function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "–";
  let v = bytes;
  let u = 0;
  while (v >= 1024 && u < UNITS.length - 1) {
    v /= 1024;
    u++;
  }
  if (u === 0) return `${fmtNumber(v)} Bytes`;
  // 15.97 GB → "16 GB" statt "16.0 GB"
  const rounded = Math.round(v * 10) / 10;
  const dec = v >= 100 || Number.isInteger(rounded) ? 0 : 1;
  return `${fmtNumber(v, dec)} ${UNITS[u]}`;
}

/** MB (RAM-Riegel) → "8 GB", "512 MB" */
export function fmtMb(mb: number): string {
  return fmtBytes(mb * 1024 * 1024);
}

/** mWh → "49.2 Wh" (eine Nachkommastelle) */
export function fmtWh(mwh: number): string {
  return `${fmtNumber(mwh / 1000, 1)} Wh`;
}

/** MHz → "2.40 GHz" bzw. "800 MHz" */
export function fmtMhz(mhz: number): string {
  return mhz >= 1000 ? `${fmtNumber(mhz / 1000, 2)} GHz` : `${fmtNumber(mhz)} MHz`;
}

const pad2 = (n: number) => String(n).padStart(2, "0");

/** Akzeptiert Date, Unix-Sekunden oder "YYYY-MM-DD" (Datum ohne Uhrzeit, keine Zeitzone). */
function toDate(d: Date | number | string): Date | null {
  if (d instanceof Date) return Number.isNaN(d.getTime()) ? null : d;
  if (typeof d === "number") return Number.isFinite(d) ? new Date(d * 1000) : null;
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(d.trim());
  if (!m) return null;
  return new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
}

/** → "02.12.2026" (Datum unlesbar → "–") */
export function fmtDate(d: Date | number | string): string {
  const x = toDate(d);
  return x ? `${pad2(x.getDate())}.${pad2(x.getMonth() + 1)}.${x.getFullYear()}` : "–";
}

/** → "02.12.2026, 14:30" */
export function fmtDateTime(d: Date | number): string {
  const x = toDate(d);
  return x ? `${fmtDate(x)}, ${pad2(x.getHours())}:${pad2(x.getMinutes())}` : "–";
}

/** Laufzeit in Sekunden → "3 T 4 Std", "4 Std 12 Min", "12 Min" (wie in der Design-Vorlage) */
export function fmtUptime(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return "–";
  const d = Math.floor(sec / 86400);
  const h = Math.floor((sec % 86400) / 3600);
  const m = Math.floor((sec % 3600) / 60);
  if (d > 0) return `${d} T ${h} Std`;
  if (h > 0) return `${h} Std ${m} Min`;
  return `${m} Min`;
}

/** Dauer in Sekunden → "2 Std 15 Min" (Akku-Restlaufzeit) */
export function fmtDuration(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return "–";
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  return h > 0 ? `${h} Std ${m} Min` : `${m} Min`;
}
