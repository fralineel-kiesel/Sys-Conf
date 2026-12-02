// Reine Design-Helfer ohne DOM – damit scripts/design.test.ts sie prüfen kann.
// Die Farben selbst stehen NUR in src/styles.css (:root).

/** Schriftgrösse in px: Standard und Grenzen (Strg +/−/0, Einstellungen). */
export const FONT_DEFAULT = 12;
export const FONT_MIN = 10;
export const FONT_MAX = 18;

/** Schriftgrösse auf den erlaubten Bereich begrenzen (ganze Pixel). */
export function clampFont(px: number): number {
  if (!Number.isFinite(px)) return FONT_DEFAULT;
  return Math.max(FONT_MIN, Math.min(FONT_MAX, Math.round(px)));
}

/** "#rrggbb" → relative Helligkeit nach WCAG 2.x */
function luminance(hex: string): number {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) throw new Error(`keine Hex-Farbe: ${hex}`);
  const n = parseInt(m[1], 16);
  const ch = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * ch[0] + 0.7152 * ch[1] + 0.0722 * ch[2];
}

/** Kontrastverhältnis zweier Farben (1 … 21). */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}
