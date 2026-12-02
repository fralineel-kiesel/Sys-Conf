// Bericht exportieren: Sheet mit Abschnitten (Checkboxen), Format (HTML | Text), Hinweis
// und [Abbrechen] [In Zwischenablage] [Speichern …]. Fehlende Daten der gewählten
// Abschnitte werden beim Erzeugen nachgeladen (mit Fortschritt). Nach dem Speichern:
// [Datei öffnen] [Ordner öffnen].
//
// Der Dialog kennt keine Module: Die Abschnitte kommen aus src/reportregistry.ts.
import { backend, errorText } from "../api";
import { info } from "../infostore";
import { render, reportFileName, type ReportFormat, type ReportSection } from "../report";
import { reportProviders, type ReportProvider } from "../reportregistry";
import { reportMeta } from "../reportsections";
import { state } from "../state";
import { copyText, h, prefs } from "./dom";
import { icon } from "./icons";
import { status } from "./statusbar";
import { checkbox, choice, progress, tbutton } from "./widgets";

const PRIVACY_HINT = "Der Bericht enthält Seriennummer, Computername und Netzwerkdaten. Vor dem Weitergeben prüfen.";

let open = false;

/** Bericht-Dialog öffnen (Toolbar „Bericht“, Übersicht, Befehlspalette). */
export async function openReportDialog(): Promise<void> {
  if (open) return;
  open = true;
  try {
    // Welche Abschnitte gibt es auf diesem Gerät? (z. B. Akku nur mit Akku)
    const providers: ReportProvider[] = [];
    for (const p of reportProviders()) {
      if (!p.available || (await p.available().catch(() => false))) providers.push(p);
    }
    await showSheet(providers);
  } finally {
    open = false;
  }
}

/** Abschnitte erzeugen – ein gescheiterter Abschnitt bricht den Bericht nicht ab. */
async function buildSections(chosen: ReportProvider[], onProgress: (done: number, label: string) => void): Promise<ReportSection[]> {
  let done = 0;
  return Promise.all(
    chosen.map(async (p) => {
      let s: ReportSection;
      try {
        s = await p.build();
      } catch (err) {
        s = { id: p.id, title: p.title, rows: [], tables: [], notes: [`Dieser Abschnitt konnte nicht erzeugt werden: ${errorText(err)}`] };
      }
      done++;
      onProgress(done, p.title);
      return s;
    }),
  );
}

async function makeReport(format: ReportFormat, chosen: ReportProvider[], onProgress: (done: number, label: string) => void): Promise<string> {
  const sections = await buildSections(chosen, onProgress);
  // Kopf: Modell und Seriennummer aus dem System-Abschnitt (wird bei Bedarf nachgeladen)
  const sys = await info.load("system").catch(() => undefined);
  const meta = reportMeta(sys, state.hostname, __APP_VERSION__, state.isAdmin);
  return render(format, meta, sections);
}

/** HTML als formatierten Text + Klartext in die Zwischenablage (Text: nur Klartext). */
async function toClipboard(format: ReportFormat, content: string, chosen: ReportProvider[]): Promise<boolean> {
  if (format === "html" && typeof ClipboardItem !== "undefined" && navigator.clipboard?.write) {
    try {
      const plain = await makeReport("text", chosen, () => {});
      await navigator.clipboard.write([
        new ClipboardItem({
          "text/html": new Blob([content], { type: "text/html" }),
          "text/plain": new Blob([plain], { type: "text/plain" }),
        }),
      ]);
      return true;
    } catch {
      /* Rückfall unten */
    }
  }
  return copyText(content);
}

function showSheet(providers: ReportProvider[]): Promise<void> {
  return new Promise((resolve) => {
    const chosen = new Set(providers.filter((p) => p.defaultOn).map((p) => p.id));
    let format: ReportFormat = prefs.get("reportFormat", "html") === "text" ? "text" : "html";
    let busy = false;

    const close = () => {
      document.removeEventListener("keydown", onKey, true);
      backdrop.remove();
      resolve();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) {
        e.preventDefault();
        close();
      }
    };

    const checks = h(
      "div",
      { class: "check-grid" },
      ...providers.map((p) =>
        checkbox(p.title, chosen.has(p.id), (v) => {
          if (v) chosen.add(p.id);
          else chosen.delete(p.id);
          updateButtons();
        }),
      ),
    );
    const formatChoice = choice<ReportFormat>(
      [
        { value: "html", label: "HTML", title: "Eine Datei zum Anschauen, Drucken oder Anhängen" },
        { value: "text", label: "Text", title: "Klartext für Tickets und Mails" },
      ],
      format,
      (v) => {
        format = v;
        prefs.set("reportFormat", v);
      },
    );
    const progressBar = progress(0, { label: "Fortschritt" });
    const progressText = h("span", { class: "dim small" });
    const progressRow = h("div", { class: "report-progress" }, progressBar, progressText);
    progressRow.hidden = true;
    const errorLine = h("p", { class: "tag-err" });
    errorLine.hidden = true;

    const cancelBtn = tbutton("Abbrechen", { onclick: () => !busy && close() });
    const clipBtn = tbutton("In Zwischenablage", { onclick: () => void run("clipboard") });
    const saveBtn = tbutton("Speichern …", { primary: true, onclick: () => void run("save") });
    const actions = h("div", { class: "dialog-actions" }, cancelBtn, clipBtn, saveBtn);

    const selected = () => providers.filter((p) => chosen.has(p.id));
    function updateButtons(): void {
      const none = chosen.size === 0;
      clipBtn.disabled = busy || none;
      saveBtn.disabled = busy || none;
      cancelBtn.disabled = busy;
    }

    const main = h(
      "div",
      { class: "sheet-main" },
      h("div", { class: "sheet-title" }, "Bericht exportieren"),
      h("div", { class: "report-label" }, "Abschnitte"),
      checks,
      h("div", { class: "report-label" }, "Format"),
      formatChoice.el,
      h("p", {}, PRIVACY_HINT),
      progressRow,
      errorLine,
      actions,
    );
    const box = h(
      "div",
      { class: "sheet sheet-wide", role: "dialog", "aria-modal": "true", "aria-label": "Bericht exportieren" },
      h("div", { class: "sheet-icon ic-dark" }, icon("report")),
      main,
    );
    const backdrop = h("div", { class: "dialog-backdrop" }, box);
    backdrop.addEventListener("mousedown", (e) => {
      if (e.target === backdrop && !busy) close();
    });

    /** Nach dem Speichern: Pfad und [Datei öffnen] [Ordner öffnen] [Fertig]. */
    const showSaved = (path: string) => {
      const openIt = (folder: boolean) => backend.reportOpen(folder).catch((err) => status(errorText(err), "error"));
      const done = tbutton("Fertig", { primary: true, onclick: close });
      main.replaceChildren(
        h("div", { class: "sheet-title" }, "Bericht gespeichert"),
        h("p", {}, path),
        h("div", { class: "dialog-actions" }, tbutton("Datei öffnen", { onclick: () => void openIt(false) }), tbutton("Ordner öffnen", { onclick: () => void openIt(true) }), done),
      );
      done.focus();
    };

    async function run(what: "clipboard" | "save"): Promise<void> {
      const list = selected();
      if (!list.length) return;
      busy = true;
      updateButtons();
      errorLine.hidden = true;
      progressRow.hidden = false;
      progressText.textContent = "Daten werden gesammelt …";
      const bar = progressBar.querySelector(".progress-fill") as HTMLElement;
      bar.style.width = "0%";
      try {
        const content = await makeReport(format, list, (done, label) => {
          bar.style.width = `${Math.round((done / list.length) * 100)}%`;
          progressText.textContent = `${label} fertig (${done} von ${list.length})`;
        });
        if (what === "clipboard") {
          const ok = await toClipboard(format, content, list);
          status(ok ? "Bericht in die Zwischenablage kopiert" : "Kopieren fehlgeschlagen", ok ? "ok" : "error");
          if (ok) return close();
          throw "Kopieren in die Zwischenablage ist fehlgeschlagen.";
        }
        const ext = format === "html" ? "html" : "txt";
        // Textdatei mit Windows-Zeilenenden (sauber in jedem Editor)
        const data = format === "text" ? content.replace(/\n/g, "\r\n") : content;
        const saved = await backend.reportSave(ext, reportFileName(state.hostname || "PC", new Date(), format), data);
        if (!saved) {
          progressText.textContent = "Speichern abgebrochen.";
          return;
        }
        status(`Bericht gespeichert: ${saved.path}`, "ok");
        showSaved(saved.path);
      } catch (err) {
        errorLine.textContent = errorText(err);
        errorLine.hidden = false;
        status(errorText(err), "error");
      } finally {
        busy = false;
        updateButtons();
      }
    }

    updateButtons();
    document.addEventListener("keydown", onKey, true);
    document.body.append(backdrop);
    saveBtn.focus();
  });
}
