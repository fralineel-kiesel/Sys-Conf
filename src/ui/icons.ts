// Eigene, einfache Strich-Icons (inline SVG). Keine Emojis, keine Apple-Grafiken,
// kein Icon-Font aus dem Netz. Die Farbe kommt über `color` (stroke="currentColor")
// aus einer CSS-Klasse (ic-blue, ic-red …) – so bleibt jede Farbe in styles.css.
//
// Alle Icons sind statische Zeichenketten aus diesem Modul → innerHTML ist unbedenklich.

const P16 = 'viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"';
const P20 = 'viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"';
const P28 = 'viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"';

const ICONS = {
  // Seitenleiste (16er-Raster, wie in der Vorlage)
  home: `<svg ${P16}><path d="M2.5 8L8 3.2 13.5 8v5.3h-11z"/></svg>`,
  info: `<svg ${P16}><circle cx="8" cy="8" r="5.5"/><path d="M8 7.2V11M8 5v.2"/></svg>`,
  temp: `<svg ${P16}><path d="M6.5 9.3V4a1.5 1.5 0 0 1 3 0v5.3a2.5 2.5 0 1 1-3 0z"/></svg>`,
  globe: `<svg ${P16}><circle cx="8" cy="8" r="5.5"/><path d="M2.5 8h11M8 2.5c2 2 2 9 0 11M8 2.5c-2 2-2 9 0 11"/></svg>`,
  check: `<svg ${P16} stroke-width="1.6"><path d="M3 8.5l3 3 7-7"/></svg>`,
  gauge: `<svg ${P16}><path d="M2.8 11.5a5.5 5.5 0 1 1 10.4 0"/><path d="M8 10l2.6-3"/></svg>`,
  window: `<svg ${P16}><rect x="2.5" y="3" width="11" height="10" rx="1"/><path d="M2.5 6h11"/></svg>`,
  sliders: `<svg ${P16}><path d="M3 5h10M3 11h10"/><circle class="knob" cx="6" cy="5" r="1.5"/><circle class="knob" cx="10" cy="11" r="1.5"/></svg>`,
  palette: `<svg ${P16}><rect x="2.5" y="2.5" width="11" height="11" rx="1.5"/><path d="M5 6h6M5 8h6M5 10h3"/></svg>`,

  // Toolbar (20er-Raster)
  back: `<svg viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6.5 1.5L3 5l3.5 3.5"/></svg>`,
  forward: `<svg viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 1.5L7 5 3.5 8.5"/></svg>`,
  refresh: `<svg ${P20}><path d="M15.5 8A6 6 0 0 0 4.6 6.2M4.5 12a6 6 0 0 0 10.9 1.8"/><path d="M4.4 3v3.4h3.4M15.6 17v-3.4h-3.4"/></svg>`,
  report: `<svg ${P20}><path d="M5.5 2.5h6l3.5 3.5v11.5h-9.5z"/><path d="M11.5 2.5V6H15"/></svg>`,
  shield: `<svg ${P20}><path d="M10 2.5l6 2.5v4.5c0 4-2.6 6.6-6 8-3.4-1.4-6-4-6-8V5z"/></svg>`,
  compact: `<svg ${P20}><rect x="2.5" y="4" width="15" height="12" rx="1.5"/><rect x="10" y="10" width="5" height="4" rx=".5"/></svg>`,
  search: `<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="5" cy="5" r="3.6"/><path d="M7.7 7.7L11 11"/></svg>`,
  terminal: `<svg ${P16}><rect x="1.8" y="2.8" width="12.4" height="10.4" rx="1.2"/><path d="M4.5 6.2L6.6 8 4.5 9.8M8 10h3.3"/></svg>`,
  copy: `<svg ${P16}><rect x="5" y="5" width="8.5" height="8.5" rx="1"/><path d="M11 5V3.5a1 1 0 0 0-1-1H3.5a1 1 0 0 0-1 1V10a1 1 0 0 0 1 1H5"/></svg>`,
  pause: `<svg ${P20}><path d="M7.5 4.5v11M12.5 4.5v11"/></svg>`,
  play: `<svg ${P20}><path d="M6.5 4.5l9 5.5-9 5.5z"/></svg>`,
  folder: `<svg ${P16}><path d="M2 4.5a1 1 0 0 1 1-1h3l1.5 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z"/></svg>`,

  // Grosse Seiten-Icons (28er-Raster)
  laptop: `<svg ${P28}><rect x="5" y="6" width="18" height="12" rx="1.5"/><path d="M2.5 21.5h23l-1.5-2.5h-20z"/></svg>`,
  // Desktop/Mini-PC (Übersicht, wenn das Gerät nicht tragbar ist)
  desktop: `<svg ${P28}><rect x="4" y="5" width="20" height="13" rx="1.5"/><path d="M11 22.5h6M14 18v4.5"/></svg>`,
  warning: `<svg viewBox="0 0 40 40" fill="none" stroke-linejoin="round"><path class="warn-fill" d="M20 4.5L37 34.5H3z" stroke-width="2"/><path d="M20 15v9M20 28.5v.5" stroke="currentColor" stroke-width="3.2" stroke-linecap="round"/></svg>`,
  question: `<svg viewBox="0 0 40 40" fill="none" stroke-linecap="round"><circle class="info-fill" cx="20" cy="20" r="16" stroke-width="2"/><path d="M15.5 15.5a4.5 4.5 0 1 1 6.3 4.1c-1.2.6-1.8 1.4-1.8 2.7v1M20 28.5v.5" stroke="currentColor" stroke-width="3"/></svg>`,

  // Glyphen in den Fensterknöpfen und kleine Zeichen
  wbMin: `<svg viewBox="0 0 8 8" fill="none" stroke-width="1.6" stroke-linecap="round"><path d="M1.5 4h5"/></svg>`,
  wbMax: `<svg viewBox="0 0 8 8" fill="none" stroke-width="1.6" stroke-linecap="round"><path d="M4 1.5v5M1.5 4h5"/></svg>`,
  wbRestore: `<svg viewBox="0 0 8 8" fill="none" stroke-width="1.3" stroke-linejoin="round"><path d="M1.5 3h3.5v3.5h-3.5zM3 3V1.5h3.5V5H5"/></svg>`,
  wbClose: `<svg viewBox="0 0 8 8" fill="none" stroke-width="1.6" stroke-linecap="round"><path d="M2 2l4 4M6 2L2 6"/></svg>`,
  triangle: `<svg viewBox="0 0 10 10"><path d="M3 1.5L8 5 3 8.5z"/></svg>`,
  external: `<svg ${P16}><path d="M9 2.5h4.5V7M13.5 2.5L7.5 8.5"/><path d="M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3"/></svg>`,
  // Etappe 7: Reparaturen in Checks (Schraubenschlüssel)
  wrench: `<svg ${P16}><path d="M10.6 2.6a3 3 0 0 0-3.7 3.9L2.8 10.6a1.4 1.4 0 0 0 2 2l4.1-4.1a3 3 0 0 0 3.9-3.7l-1.8 1.8-1.7-.4-.4-1.7z"/></svg>`,
  lock: `<svg ${P16}><rect x="3.5" y="7" width="9" height="6.5" rx="1"/><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/></svg>`,
} as const;

export type IconName = keyof typeof ICONS;

/** Farbklassen aus styles.css (.ic-blue usw.) */
export type IconColor = "blue" | "red" | "green" | "orange" | "gray" | "dark";

/** Icon als SVG-Element. `color` setzt die Klasse ic-<color> (Farbe aus styles.css). */
export function icon(name: IconName, color?: IconColor): SVGSVGElement {
  const t = document.createElement("template");
  t.innerHTML = ICONS[name]; // eigene, statische Zeichenkette
  const svg = t.content.firstElementChild as SVGSVGElement;
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  if (color) svg.classList.add(`ic-${color}`);
  return svg;
}
