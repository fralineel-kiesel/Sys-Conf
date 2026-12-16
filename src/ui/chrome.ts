// Fensterrahmen: eigene Titelleiste (decorations: false) + Toolbar als EIN grauer Verlauf.
//
// * Ziehen: data-tauri-drag-region="deep" – Tauri startet beim Mausdruck das
//   Verschieben über Windows selbst. Darum funktionieren Aero Snap (an den Rand
//   ziehen) und Doppelklick = Maximieren wie bei einem normalen Fenster.
//   Buttons und Eingabefelder im Bereich blockieren das Ziehen automatisch.
// * Fensterknöpfe rechts in der Windows-Reihenfolge: Minimieren, Maximieren/
//   Wiederherstellen, Schliessen – im Aqua-Gel-Look (Symbol beim Darüberfahren).
// * Schliessen ruft window.close() → Rust bekommt CloseRequested, damit
//   „In den Tray minimieren“ weiter funktioniert.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "../api";
import { h, logo } from "./dom";
import { icon, type IconName } from "./icons";
import { status } from "./statusbar";
import { searchField, texButton } from "./widgets";

export interface ChromeHandlers {
  back(): void;
  forward(): void;
  refresh(): void;
  /** Bericht-Dialog öffnen */
  report(): void;
  restartAsAdmin(): void;
  toggleCompact(): void;
  /** Suchfeld: öffnet die Befehlspalette mit dem getippten Text */
  openPalette(prefill: string): void;
}

export interface Chrome {
  el: HTMLElement;
  setNav(canBack: boolean, canForward: boolean): void;
  setAdmin(isAdmin: boolean): void;
  setRefreshing(busy: boolean): void;
  setCompact(on: boolean): void;
  /** „Kompakt“-Knopf zeigen (nur im Modul Netz) */
  setCompactVisible(on: boolean): void;
}

function winButton(cls: string, label: string, glyph: IconName, onclick: () => void): HTMLButtonElement {
  return h("button", { class: `wb ${cls}`, type: "button", title: label, "aria-label": label, onclick }, icon(glyph));
}

export function createChrome(handlers: ChromeHandlers): Chrome {
  const win = isTauri ? getCurrentWindow() : null;
  const mock = (what: string) => status(`Mock: ${what} (geht nur in der echten App)`);

  const maxBtn = winButton("wb-max", "Maximieren", "wbMax", () => (win ? void win.toggleMaximize() : mock("Maximieren")));
  const buttons = h(
    "div",
    { class: "winbtns" },
    winButton("wb-min", "Minimieren", "wbMin", () => (win ? void win.minimize() : mock("Minimieren"))),
    maxBtn,
    winButton("wb-close", "Schliessen", "wbClose", () => (win ? void win.close() : mock("Schliessen"))),
  );

  // Symbol Maximieren ↔ Wiederherstellen passend zum Fensterzustand
  const syncMax = async () => {
    if (!win) return;
    const max = await win.isMaximized().catch(() => false);
    const label = max ? "Wiederherstellen" : "Maximieren";
    maxBtn.title = label;
    maxBtn.setAttribute("aria-label", label);
    maxBtn.replaceChildren(icon(max ? "wbRestore" : "wbMax"));
  };
  window.addEventListener("resize", () => void syncMax());
  void syncMax();

  // Inaktives Fenster: Titel und Knöpfe grau (wie beim Mac)
  window.addEventListener("blur", () => document.body.classList.add("inactive"));
  window.addEventListener("focus", () => document.body.classList.remove("inactive"));

  const titlebar = h(
    "div",
    { class: "titlebar" },
    h("div", { class: "titlebar-left" }, appIcon()),
    h("span", { class: "titlebar-title" }, "Sys-Conf"),
    buttons,
  );

  // --- Toolbar ---------------------------------------------------------------------
  const backBtn = texButton("Zurück", "back", { iconOnly: true, onclick: handlers.back, title: "Zurück (Alt+←)" });
  const fwdBtn = texButton("Vorwärts", "forward", { iconOnly: true, onclick: handlers.forward, title: "Vorwärts (Alt+→)" });
  const refreshBtn = texButton("Aktualisieren", "refresh", { onclick: handlers.refresh, title: "Daten neu laden (F5)" });
  const reportBtn = texButton("Bericht", "report", { onclick: handlers.report, title: "Bericht exportieren (HTML oder Text)" });
  const adminBtn = texButton("Als Admin", "shield", { onclick: handlers.restartAsAdmin });
  const compactBtn = texButton("Kompakt", "compact", {
    onclick: handlers.toggleCompact,
    title: "Kompaktmodus: kleines Fenster, immer im Vordergrund",
  });
  const search = searchField("Suchen (Strg+K)", "Befehle und Seiten suchen");
  // Das Feld ist nur der Einstieg: Fokus/Tippen öffnet die Befehlspalette
  const open = () => {
    const text = search.input.value;
    search.input.value = "";
    search.input.blur();
    handlers.openPalette(text);
  };
  search.input.addEventListener("focus", open);
  search.input.addEventListener("input", open);

  const toolbar = h(
    "div",
    { class: "toolbar-row" },
    h("div", { class: "tex-group" }, backBtn, fwdBtn),
    refreshBtn,
    reportBtn,
    adminBtn,
    compactBtn,
    h("div", { class: "spacer" }),
    search.el,
  );

  const el = h("div", { class: "chrome", "data-tauri-drag-region": "deep" }, titlebar, toolbar);

  return {
    el,
    setNav(canBack, canForward) {
      backBtn.disabled = !canBack;
      fwdBtn.disabled = !canForward;
    },
    setAdmin(isAdmin) {
      adminBtn.disabled = isAdmin;
      adminBtn.title = isAdmin
        ? "Sys-Conf läuft bereits mit Administratorrechten"
        : "Sys-Conf als Administrator neu starten (Windows fragt nach)";
    },
    setRefreshing(busy) {
      refreshBtn.disabled = busy;
    },
    setCompactVisible(on) {
      // „Kompakt“ hat Ansichten für Netz und Temps – der Knopf steht darum nur in diesen Modulen.
      // Palette und Tray-Menü bieten den Kompaktmodus weiterhin überall an (sonst mit Netz).
      compactBtn.hidden = !on;
    },
    setCompact(on) {
      compactBtn.title = on ? "Zurück zur normalen Ansicht" : "Kompaktmodus: kleines Fenster, immer im Vordergrund";
    },
  };
}

/** Kleines App-Logo links in der Titelleiste. */
function appIcon(): HTMLElement {
  const el = logo();
  el.className = "app-icon";
  return el;
}
