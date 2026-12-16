// Sheet „Anwenden“ des Moduls Einrichten – EIN Ablauf für alles:
//   Vorschau in drei Gruppen (Einstellungen · Apps entfernen · Programme installieren) mit je einem
//   Kopfsatz → Häkchen für die nicht rückgängig machbaren Gruppen (+ Lizenzhäkchen) → [Anwenden] →
//   Fortschritt (anhalten nach dem laufenden Schritt) → Ergebnis je Schritt.
// Ausgeführt wird genau der Plan, den die Vorschau zeigt (es geht nur seine ID + die Häkchen ans Backend).
import { backend, errorText } from "../../api";
import { events } from "../../events";
import { restoreRequest } from "../../perfutil";
import { ACK_TEXT, ALL_USERS_TEXT, gate, KIND_LABEL, LICENSE_TEXT, mergeRows, OWN_ACCOUNT_TEXT, resultSummary } from "../../setuputil";
import type { Ack, SetupPlan, SetupRequest, SetupResult, SetupStep, StepKind } from "../../setuptypes";
import { h, replaceChildren, type Child } from "../../ui/dom";
import { status } from "../../ui/statusbar";
import { adminBadge, badge, checkbox, needsAdmin, noticeBox, progress, radio, tbutton } from "../../ui/widgets";
import { openPlanSheet, openShell } from "../power/sheet";
import { groupHead, resultList, type LinkOpener } from "./parts";

/** Herstellerseite bei gescheiterten Browsern (Etappe 7) */
export interface VendorLinks {
  linkFor: (programId: string) => string | null;
  opener: LinkOpener;
}

const KINDS: StepKind[] = ["einstellung", "appEntfernen", "programmInstallieren"];

/** Liste einer Gruppe (Galerie und Sheet). */
function groupRows(kind: StepKind, steps: SetupStep[]): Child[] {
  const list = mergeRows(steps.filter((s) => s.kind === kind));
  const change = list.filter((s) => s.action === "change");
  const skip = list.filter((s) => s.action === "skip");
  const same = list.filter((s) => s.action === "same");
  const parts: Child[] = [groupHead(kind, change.length)];
  if (change.length)
    parts.push(
      h(
        "div",
        { class: "perf-plan" },
        ...change.map((s) => {
          const notes = s.notes.length ? h("span", { class: "perf-plan-note warn-text" }, s.notes.join(" · ")) : null;
          if (kind === "einstellung") return h("div", { class: "perf-plan-row" }, h("span", {}, s.label, notes), h("span", {}, h("span", { class: "dim" }, s.fromText), " → ", h("strong", {}, s.toText)));
          if (kind === "appEntfernen") return h("div", { class: "perf-plan-row" }, h("span", {}, s.label, notes), h("span", { class: "dim" }, s.publisher));
          return h(
            "div",
            { class: "perf-plan-row" },
            h("span", {}, s.label, s.custom ? badge("aus dem Preset", "warn", "aus dem Preset, nicht von Sys-Conf geprüft") : null, h("span", { class: "perf-plan-note dim" }, s.publisher), notes),
            h("code", { class: "setup-id" }, s.id),
          );
        }),
      ),
    );
  if (skip.length) parts.push(h("ul", { class: "sheet-list perf-skip" }, ...skip.map((s) => h("li", {}, h("strong", {}, s.label), ` – ${s.reason}`))));
  if (skip.some((s) => s.reason.includes("Adminrechten"))) parts.push(needsAdmin());
  if (same.length) parts.push(h("p", { class: "dim small" }, `${same.length} schon erledigt (${same.map((s) => s.label).join(", ")}).`));
  return parts;
}

/** Vorschau-Inhalt ohne Häkchen (auch für die Galerie). */
export function setupPreview(plan: SetupPlan): HTMLElement {
  const parts: Child[] = plan.notes.map((n) => h("p", { class: n.includes("Funktionsupdates") || n.includes("Preset") ? "warn-text small" : "dim small" }, n));
  for (const k of KINDS) if (plan.steps.some((s) => s.kind === k)) parts.push(h("div", { class: "setup-group" }, ...groupRows(k, plan.steps)));
  return h("div", { class: "perf-preview setup-preview" }, ...parts);
}

/** Ergebnis-Inhalt (auch für die Galerie). */
export function setupResultView(r: SetupResult, vendor?: VendorLinks): HTMLElement {
  const parts: Child[] = [h("div", { class: "perf-result-sum" }, resultSummary(r))];
  if (r.snapshotError) parts.push(noticeBox({ title: "Einstellungen nicht geändert", text: `Die Sicherung liess sich nicht anlegen – darum hat Sys-Conf keine Einstellung geändert. (${r.snapshotError})` }));
  if (r.cancelled) parts.push(h("p", { class: "warn-text" }, "Angehalten – bereits Erledigtes bleibt. Einstellungen gehen über „Rückgängig“ zurück, Apps und Programme nicht."));
  for (const k of KINDS) {
    const rows = r.rows.filter((x) => x.kind === k && !(k === "einstellung" && x.result === "alreadyDone"));
    if (!rows.length) continue;
    parts.push(h("div", { class: "report-label" }, KIND_LABEL[k] === "Einstellung" ? "Einstellungen" : KIND_LABEL[k] === "App entfernen" ? "Apps entfernen" : "Programme installieren"), resultList(rows, vendor));
  }
  if (r.rows.some((x) => x.needsAdmin && x.result !== "done")) parts.push(h("div", { class: "small" }, "Einiges geht nur mit Adminrechten: ", needsAdmin()));
  if (r.reboot) parts.push(h("p", { class: "warn-text" }, "Mindestens ein Programm braucht einen Neustart zum Abschluss. Sys-Conf startet nie selbst neu."));
  if (r.rows.some((x) => x.kind === "einstellung" && x.result === "done")) parts.push(h("p", { class: "dim small" }, "Manche Einstellungen wirken erst im nächsten Explorer-Fenster oder nach erneuter Anmeldung. Sys-Conf meldet nie ab und startet den Explorer nicht neu."));
  if (r.logError) parts.push(h("p", { class: "dim small" }, `Protokoll nicht geschrieben: ${r.logError}`));
  return h("div", { class: "perf-result-view" }, ...parts);
}

/** Text der Fortschrittszeile. */
function progressLine(group: number, done: number, total: number, label: string): string {
  const name = group === 1 ? "Einstellungen" : group === 2 ? "Apps entfernen" : "Programme installieren";
  const step = total ? ` (${Math.min(done + 1, total)} von ${total})` : "";
  return `Gruppe ${group} von 3: ${name}${label ? ` – ${label}` : ""}${step}`;
}

/**
 * Sheet öffnen. Nichts passiert, bis man im Sheet [Anwenden] klickt.
 * `onDone(applied)` läuft beim Schliessen (die Seite liest dann neu).
 */
export function openSetupSheet(base: SetupRequest, onDone: (applied: boolean) => void, onRunning: (on: boolean) => void, vendor?: VendorLinks): void {
  let applied = false;
  let undoSnapshot = "";
  const shell = openShell("window", "Einrichten anwenden", () => {
    onDone(applied);
    if (undoSnapshot) openPlanSheet(restoreRequest(undoSnapshot), () => onDone(true));
  });
  const { main } = shell;
  const ack: Ack = { apps: false, programs: false, licenses: false };
  let allUsers = base.allUsers;

  const showError = (title: string, err: unknown) => {
    shell.busy(false);
    onRunning(false);
    replaceChildren(main, h("div", { class: "sheet-title" }, title), h("p", { class: "tag-err" }, errorText(err)), h("div", { class: "dialog-actions" }, tbutton("Schliessen", { primary: true, onclick: () => shell.close() })));
  };

  const preview = async () => {
    replaceChildren(main, h("div", { class: "sheet-title" }, "Das wird ausgeführt"), h("p", { class: "dim" }, "Vorschau wird erstellt …"));
    let plan: SetupPlan;
    try {
      plan = await backend.setupPlan({ ...base, allUsers });
    } catch (e) {
      return showError("Vorschau nicht möglich", e);
    }
    const apply = tbutton("Anwenden", { primary: true, onclick: () => void run(plan) });
    const runs = h("p", { class: "small dim setup-runs" });
    const refresh = () => {
      const g = gate(plan, ack);
      apply.disabled = !g.any;
      const parts: string[] = [];
      if (plan.settingsCount) parts.push("Einstellungen");
      if (plan.appsCount) parts.push(g.apps ? "Apps entfernen" : "Apps: Häkchen fehlt");
      if (plan.programsCount) parts.push(g.programs ? "Programme installieren" : "Programme: Häkchen fehlt");
      runs.textContent = parts.length ? `Beim Anwenden: ${parts.join(" · ")}` : "Nichts zu tun – alles ist schon so (oder lässt sich hier nicht ändern).";
    };
    const extra: Child[] = [];
    // „Nur für mein Konto“ / „Für alle Konten“ – eine Wahl fürs ganze Sheet, nicht pro App
    if (plan.steps.some((s) => s.kind === "appEntfernen")) {
      const r = radio<"own" | "all">(
        [
          { value: "own", label: OWN_ACCOUNT_TEXT, title: "Ohne Adminrechte" },
          { value: "all", label: ALL_USERS_TEXT, title: "Nur mit Adminrechten" },
        ],
        allUsers ? "all" : "own",
        (v) => {
          allUsers = v === "all";
          void preview();
        },
      );
      extra.push(h("div", { class: "setup-scope" }, h("span", { class: "dim small" }, "Apps entfernen:"), r, h("span", { class: "small", title: "„Für alle Konten“ braucht Adminrechte" }, adminBadge())));
      if (allUsers && !plan.admin) extra.push(h("div", { class: "small" }, needsAdmin()));
    }
    const acks: Child[] = [];
    if (plan.appsCount) acks.push(checkbox(`Apps: ${ACK_TEXT}`, ack.apps, (v) => ((ack.apps = v), refresh())));
    if (plan.programsCount) {
      acks.push(checkbox(`Programme: ${ACK_TEXT}`, ack.programs, (v) => ((ack.programs = v), refresh())));
      acks.push(checkbox(LICENSE_TEXT, ack.licenses, (v) => ((ack.licenses = v), refresh())));
    }
    refresh();
    replaceChildren(
      main,
      h("div", { class: "sheet-title" }, "Das wird ausgeführt"),
      ...extra,
      setupPreview(plan),
      acks.length ? h("div", { class: "setup-acks" }, ...acks) : null,
      plan.settingsCount ? h("p", { class: "dim small" }, "Vor den Einstellungen sichert Sys-Conf alle Einstellungen, die es verwaltet – sie lassen sich rückgängig machen.") : null,
      runs,
      h("div", { class: "dialog-actions" }, tbutton("Abbrechen", { onclick: () => shell.close() }), apply),
    );
    (apply.disabled ? (main.querySelector(".dialog-actions .btn") as HTMLElement) : apply)?.focus();
  };

  const run = async (plan: SetupPlan) => {
    shell.busy(true);
    onRunning(true);
    const bar = progress(0, { label: "Fortschritt" });
    const fill = bar.querySelector(".progress-fill") as HTMLElement;
    const line = h("span", { class: "dim small" }, plan.settingsCount ? "Sicherung wird angelegt …" : "Wird gestartet …");
    const stop = tbutton("Nach dem laufenden Schritt anhalten", { onclick: () => void backend.setupCancel().then(() => ((line.textContent = "Wird nach dem laufenden Schritt angehalten …"), (stop.disabled = true))) });
    replaceChildren(
      main,
      h("div", { class: "sheet-title" }, "Wird ausgeführt …"),
      h("div", { class: "report-progress" }, bar, line),
      h("p", { class: "dim small" }, "Eine laufende Installation oder Deinstallation wird nie mittendrin abgebrochen. Du kannst das Modul wechseln – der Vorgang läuft weiter."),
      h("div", { class: "dialog-actions" }, stop),
    );
    const total = plan.settingsCount + plan.appsCount + plan.programsCount;
    let doneBefore = 0;
    let lastGroup = 1;
    const off = events.setupProgress.on((p) => {
      if (p.group !== lastGroup) {
        doneBefore += p.group === 2 ? plan.settingsCount : plan.appsCount;
        lastGroup = p.group;
      }
      fill.style.width = `${Math.round(((doneBefore + p.done) / Math.max(1, total)) * 100)}%`;
      line.textContent = progressLine(p.group, p.done, p.total, p.label);
    });
    let result: SetupResult;
    try {
      result = await backend.setupApply(plan.id, { ...ack });
    } catch (e) {
      off();
      status(errorText(e), "error");
      return showError("Nicht ausgeführt", e);
    }
    off();
    applied = true;
    shell.busy(false);
    onRunning(false);
    status(`Einrichten: ${resultSummary(result)}`, result.failed ? "error" : "ok", "setup");
    const undo = result.snapshotId
      ? tbutton("Einstellungen rückgängig …", {
          icon: "back",
          onclick: () => {
            undoSnapshot = result.snapshotId;
            shell.close();
          },
          title: "Nur die Einstellungen zurück auf vorher (mit Vorschau). Apps und Programme nicht.",
        })
      : null;
    const done = tbutton("Fertig", { primary: true, onclick: () => shell.close() });
    replaceChildren(main, h("div", { class: "perf-result-head" }, h("div", { class: "sheet-title" }, "Ergebnis"), undo), setupResultView(result, vendor), h("div", { class: "dialog-actions" }, done));
    done.focus();
  };

  void preview();
}
