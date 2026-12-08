// Preset-Leiste und Protokoll des Moduls Einrichten.
//   presetBar()        Auswahl · [Importieren …] · [Als Preset speichern …] · [Preset vormerken]
//   openSaveSheet()    Name/Beschreibung eingeben; Datei vorhanden → Rückfrage, nie still überschreiben
//   logContent()       Protokoll-Liste (auch Galerie) · openLogSheet()
// Ein Preset merkt nur vor – es führt nie etwas aus.
import { fmtDateTime } from "../../format";
import { foreignLogText, KIND_LABEL, RESULT_LABEL, resultKind } from "../../setuputil";
import type { LogInfo, PresetInfo } from "../../setuptypes";
import { h, replaceChildren, type Child } from "../../ui/dom";
import { confirmDialog } from "../../ui/modal";
import { statusText, tbutton } from "../../ui/widgets";
import { openShell } from "../power/sheet";

export interface PresetBarOptions {
  onPick: (file: string) => void;
  onImport: () => void;
  onSave: () => void;
  /** Vorgemerktes vorhanden? (sonst ist Speichern sinnlos) */
  canSave: boolean;
  disabled?: boolean;
}

function presetLabel(p: PresetInfo): string {
  if (p.error) return `${p.name} (nicht lesbar)`;
  const n = p.settings + p.apps + p.programs;
  return `${p.name} – ${n} ${n === 1 ? "Eintrag" : "Einträge"}${p.builtin ? " (mitgeliefert)" : ""}`;
}

/** Die Leiste oben (auch Galerie). `selected` = Dateiname. */
export function presetBar(list: PresetInfo[], selected: string, opts: PresetBarOptions): HTMLElement {
  const sel = h("select", { class: "tselect", "aria-label": "Preset" }) as HTMLSelectElement;
  for (const p of list) {
    const o = h("option", { value: p.file, disabled: !!p.error }, presetLabel(p)) as HTMLOptionElement;
    if (p.file === selected) o.selected = true;
    sel.append(o);
  }
  const current = () => list.find((p) => p.file === sel.value) ?? list[0];
  const desc = h("div", { class: "dim small setup-preset-desc" });
  const showDesc = () => {
    const p = current();
    replaceChildren(desc, p ? (p.error ? h("span", { class: "warn-text" }, p.error) : p.description || "Keine Beschreibung.") : "");
  };
  sel.addEventListener("change", showDesc);
  showDesc();
  const pick = tbutton("Preset vormerken", { primary: false, onclick: () => current() && !current()!.error && opts.onPick(current()!.file), title: "Füllt nur die Vorgemerkt-Leiste – es passiert noch nichts" });
  const imp = tbutton("Importieren …", { onclick: opts.onImport, title: "Preset-Datei prüfen und in den Ordner „Presets“ kopieren" });
  const save = tbutton("Als Preset speichern …", { onclick: opts.onSave, title: "Das aktuell Vorgemerkte als Preset-Datei speichern" });
  save.disabled = !opts.canSave || !!opts.disabled;
  pick.disabled = !!opts.disabled;
  imp.disabled = !!opts.disabled;
  sel.disabled = !!opts.disabled;
  return h(
    "div",
    { class: "setup-presetbar" },
    // Auswahlfeld höchstens 360 px, Knöpfe rechtsbündig (brechen bei schmalem Fenster geordnet um)
    h(
      "div",
      { class: "setup-preset-line" },
      h("span", { class: "setup-preset-label" }, "Preset"),
      h("span", { class: "select-wrap" }, sel),
      h("div", { class: "setup-preset-actions" }, pick, imp, save),
    ),
    desc,
  );
}

/** Name + Beschreibung abfragen. Ergebnis null = abgebrochen. */
export function openSaveSheet(onSave: (name: string, description: string) => Promise<string | null>): void {
  const shell = openShell("folder", "Als Preset speichern", () => {});
  const name = h("input", { class: "tinput", type: "text", maxlength: "80", placeholder: "z. B. Büro-Laptop", "aria-label": "Name" }) as HTMLInputElement;
  const desc = h("input", { class: "tinput", type: "text", maxlength: "300", placeholder: "Kurzer Satz (optional)", "aria-label": "Beschreibung" }) as HTMLInputElement;
  const msg = h("p", { class: "tag-err small" });
  const ok = tbutton("Speichern", { primary: true });
  const submit = async () => {
    ok.disabled = true;
    const err = await onSave(name.value, desc.value);
    if (err === null) shell.close();
    else {
      msg.textContent = err;
      ok.disabled = false;
    }
  };
  ok.addEventListener("click", () => void submit());
  name.addEventListener("keydown", (e) => {
    if (e.key === "Enter") void submit();
  });
  replaceChildren(
    shell.main,
    h("div", { class: "sheet-title" }, "Als Preset speichern"),
    h("p", { class: "dim small" }, "Gespeichert wird nur, was vorgemerkt ist: Einstellungs-IDs mit Wert, IDs von Apps und winget-IDs – keine Gerätekennung, kein Benutzername, keine Pfade. Ordner: „Presets“ im Datenordner."),
    h("label", { class: "setup-field" }, h("span", {}, "Name"), name),
    h("label", { class: "setup-field" }, h("span", {}, "Beschreibung"), desc),
    msg,
    h("div", { class: "dialog-actions" }, tbutton("Abbrechen", { onclick: () => shell.close() }), ok),
  );
  name.focus();
}

/** Datei vorhanden → nachfragen. */
export function confirmOverwrite(file: string): Promise<boolean> {
  return confirmDialog({ title: "Preset ersetzen?", message: `„${file}“ gibt es schon. Ersetzen?`, confirmText: "Ersetzen", danger: true });
}

/** Protokoll-Liste (auch Galerie). */
export function logContent(log: LogInfo): HTMLElement {
  const parts: Child[] = [h("p", { class: "dim small" }, "Alles, was Sys-Conf im Modul Einrichten ausgeführt hat – ohne Befehlszeilen, Pfade oder Ausgaben. Höchstens 200 Einträge pro Gerät und Benutzer.")];
  if (log.notice) parts.push(h("p", { class: "warn-text" }, log.notice));
  if (!log.entries.length) parts.push(h("p", {}, "Noch keine Einträge auf diesem Gerät."));
  else
    parts.push(
      h(
        "ul",
        { class: "perf-history setup-log" },
        ...log.entries.map((e) =>
          h(
            "li",
            {},
            h("span", { class: "perf-hist-when" }, fmtDateTime(e.at)),
            statusText(resultKind(e.result), RESULT_LABEL[e.result]),
            h("span", { class: "perf-hist-label" }, h("span", { class: "dim" }, `${KIND_LABEL[e.kind]}: `), e.label, e.reason ? h("span", { class: "dim small" }, ` – ${e.reason}`) : null),
          ),
        ),
      ),
    );
  if (log.hiddenForeign) parts.push(h("p", { class: "dim small" }, foreignLogText(log.hiddenForeign)));
  return h("div", { class: "perf-history-view" }, ...parts);
}

export function openLogSheet(log: LogInfo): void {
  const shell = openShell("report", "Protokoll", () => {});
  const done = tbutton("Schliessen", { primary: true, onclick: () => shell.close() });
  replaceChildren(shell.main, h("div", { class: "sheet-title" }, "Protokoll"), logContent(log), h("div", { class: "dialog-actions" }, done));
  done.focus();
}
