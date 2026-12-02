// Konsole: einklappbarer Bereich unten (nur im Modul Netz), zeigt die Live-Ausgabe aller Befehle.
// Ablauf pro Befehl:  "> ipconfig /renew"  →  Ausgabe  →  "[beendet - Code 0]"
// Bei Abläufen zusätzlich Schrittmarker: "[1/3] ipconfig /release"
import { events } from "../events";
import { copyText, h, prefs } from "./dom";
import { icon } from "./icons";
import { status } from "./statusbar";
import { statusText, tbutton } from "./widgets";

const MAX_LINES = 5000;

export function createConsole(): HTMLElement {
  const body = h("div", { class: "console-body", tabindex: "0", "aria-label": "Konsolenausgabe" });
  const running = statusText("ok", "läuft");
  running.hidden = true;
  const count = h("span", { class: "dim" });
  const toggle = h(
    "button",
    { class: "disclosure", type: "button", title: "Konsole ein-/ausklappen", "aria-controls": "console-body" },
    icon("triangle"),
    "Konsole",
  );
  body.id = "console-body";

  const el = h(
    "section",
    { class: "console", "aria-label": "Konsole" },
    h(
      "div",
      { class: "console-head" },
      toggle,
      running,
      count,
      h("span", { class: "spacer" }),
      tbutton("Kopieren", { onclick: () => void copyAll(), title: "Gesamte Ausgabe kopieren" }),
      tbutton("Leeren", { onclick: () => clear(), title: "Ausgabe leeren" }),
    ),
    body,
  );

  const setCollapsed = (collapsed: boolean) => {
    el.classList.toggle("collapsed", collapsed);
    toggle.setAttribute("aria-expanded", String(!collapsed));
    prefs.set("consoleCollapsed", collapsed ? "1" : "0");
  };
  setCollapsed(prefs.get("consoleCollapsed", "1") === "1");
  toggle.addEventListener("click", () => setCollapsed(!el.classList.contains("collapsed")));

  const updateCount = () => {
    const n = body.childElementCount;
    count.textContent = n ? `${n} Zeilen` : "";
  };

  // Nur automatisch nach unten scrollen, wenn man schon unten war –
  // sonst springt die Ansicht weg, während man oben etwas liest.
  const addLine = (text: string, cls = "") => {
    const atBottom = body.scrollHeight - body.scrollTop - body.clientHeight < 24;
    body.append(h("div", { class: `line ${cls}` }, text || " "));
    while (body.childElementCount > MAX_LINES) body.firstElementChild?.remove();
    if (atBottom) body.scrollTop = body.scrollHeight;
    updateCount();
  };

  let active = 0;
  const setRunning = (delta: number) => {
    active = Math.max(0, active + delta);
    running.hidden = active === 0;
  };

  events.started.on((e) => {
    setCollapsed(false); // bei neuem Befehl Konsole aufklappen
    setRunning(+1);
    addLine(`> ${e.commandLine}`, "line-cmd");
    body.scrollTop = body.scrollHeight;
  });
  const multiStep = new Set<number>(); // runIds von Abläufen mit Schritten
  events.step.on((e) => {
    multiStep.add(e.runId);
    addLine(`[${e.index}/${e.total}] ${e.label}${e.recovery ? "   (Wiederherstellung)" : ""}`, "line-step");
  });
  events.output.on((e) => addLine(e.line, e.stream === "stderr" ? "tag-err" : ""));
  events.finished.on((e) => {
    setRunning(-1);
    const steps = multiStep.delete(e.runId);
    if (e.cancelled) addLine("[abgebrochen]", "dim");
    else if (steps && e.failedStep !== null) {
      addLine(`[fehlgeschlagen in Schritt ${e.failedStep} - Code ${e.exitCode ?? "?"}]`, "tag-err");
    } else addLine(`[beendet - Code ${e.exitCode ?? "?"}]`, e.exitCode === 0 ? "dim" : "tag-err");
  });

  async function copyAll(): Promise<void> {
    const text = Array.from(body.children, (l) => (l.textContent === " " ? "" : l.textContent)).join("\r\n");
    if (!text) return status("Konsole ist leer");
    if (await copyText(text)) status("kopiert: Konsolenausgabe", "ok");
    else status("Kopieren fehlgeschlagen", "error");
  }

  function clear(): void {
    body.replaceChildren();
    updateCount();
    status("Konsole geleert");
  }

  return el;
}
