// Sheets des Moduls Leistung – der EINE Schreibweg für Modi, Einzelschalter und Rückgängig:
//   Vorschau („Das wird geändert“ / „Das wird zurückgesetzt“) → [Anwenden] → Fortschritt
//   (abbrechbar zwischen zwei Einstellungen) → Ergebnis mit [Rückgängig].
// Ausgeführt wird genau der Plan, den die Vorschau zeigt (es geht nur seine ID ans Backend).
import { nav } from "../../nav";
import { backend, errorText } from "../../api";
import { events } from "../../events";
import { fmtDateTime } from "../../format";
import { HISTORY_HELP, mergeOutcomes, OUTCOME_LABEL, outcomeKind, outcomeSummary, restoreRequest } from "../../perfutil";
import type { ApplyResult, HistoryInfo, Plan, PlanRequest, PlanStep } from "../../perftypes";
import { h, replaceChildren, type Child } from "../../ui/dom";
import { icon, type IconName } from "../../ui/icons";
import { status } from "../../ui/statusbar";
import { needsAdmin, progress, statusText, tbutton } from "../../ui/widgets";

export interface Shell {
  main: HTMLElement;
  close(): void;
  busy(on: boolean): void;
}

export function openShell(ic: IconName, label: string, onClose: () => void): Shell {
  let busy = false;
  const main = h("div", { class: "sheet-main" });
  const box = h("div", { class: "sheet sheet-wide perf-sheet", role: "dialog", "aria-modal": "true", "aria-label": label }, h("div", { class: "sheet-icon ic-dark" }, icon(ic)), main);
  const backdrop = h("div", { class: "dialog-backdrop" }, box);
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape" && !busy) {
      e.preventDefault();
      close();
    }
  };
  const close = () => {
    document.removeEventListener("keydown", onKey, true);
    backdrop.remove();
    onClose();
  };
  backdrop.addEventListener("mousedown", (e) => {
    if (e.target === backdrop && !busy) close();
  });
  document.addEventListener("keydown", onKey, true);
  document.body.append(backdrop);
  return { main, close, busy: (on) => (busy = on) };
}

/** Mehrere Werte einer Zeile (z. B. drei Registry-Werte „Vorgeschlagene Inhalte“) als eine Zeile. */
function mergeSteps(steps: PlanStep[]): PlanStep[] {
  const out: PlanStep[] = [];
  for (const s of steps) {
    if (s.uiGroup && out.some((x) => x.uiGroup === s.uiGroup && x.action === s.action)) continue;
    out.push(s);
  }
  return out;
}

const GROUP_NAME: Record<string, string> = { power: "Energie", visual: "Effekte", startup: "Autostart", extras: "Extras", privacy: "Datenschutz", shell: "Explorer" };

/** Vorschau-Inhalt (auch für die Galerie). */
export function planPreview(plan: Plan): HTMLElement {
  const steps = mergeSteps(plan.steps);
  const change = steps.filter((s) => s.action === "change");
  const skip = steps.filter((s) => s.action === "skip");
  const same = steps.filter((s) => s.action === "same");
  const parts: Child[] = [];
  for (const n of plan.notes) parts.push(h("p", { class: n.includes("Akku") ? "sheet-warn warn-text" : "dim" }, n));
  if (change.length) {
    parts.push(
      h(
        "div",
        { class: "perf-plan" },
        h("div", { class: "perf-plan-row perf-plan-head" }, h("span", {}, "Einstellung"), h("span", {}, "jetzt → neu")),
        ...change.map((s) =>
          h(
            "div",
            { class: "perf-plan-row" },
            h(
              "span",
              {},
              h("span", { class: "dim" }, `${GROUP_NAME[s.group] ?? ""} · `),
              s.label,
              s.notes.length ? h("span", { class: "perf-plan-note warn-text" }, s.notes.join(" · ")) : null,
            ),
            h("span", {}, h("span", { class: "dim" }, s.fromText), " → ", h("strong", {}, s.toText)),
          ),
        ),
      ),
    );
  } else {
    parts.push(h("p", {}, "Nichts zu tun – alles ist schon so eingestellt (oder lässt sich hier nicht ändern)."));
  }
  if (skip.length) {
    parts.push(h("div", { class: "report-label" }, "Wird nicht angefasst"));
    parts.push(h("ul", { class: "sheet-list perf-skip" }, ...skip.map((s) => h("li", {}, h("strong", {}, s.label), ` – ${s.reason}`))));
    if (skip.some((s) => s.reason.includes("Adminrechte"))) parts.push(needsAdmin());
  }
  if (same.length) parts.push(h("p", { class: "dim" }, `${same.length} ${same.length === 1 ? "Einstellung ist" : "Einstellungen sind"} schon so eingestellt.`));
  return h("div", { class: "perf-preview" }, ...parts);
}

/** Ergebnis-Inhalt (auch für die Galerie). */
export function resultView(r: ApplyResult): HTMLElement {
  const rows = mergeOutcomes(r.rows).filter((x) => x.result !== "same");
  const parts: Child[] = [h("div", { class: "perf-result-sum" }, outcomeSummary(r))];
  if (r.cancelled) parts.push(h("p", { class: "warn-text" }, "Abgebrochen – Bereits Geändertes bleibt. Über „Rückgängig“ geht alles zurück auf vorher."));
  if (rows.length)
    parts.push(
      h(
        "ul",
        { class: "perf-result" },
        ...rows.map((x) =>
          h(
            "li",
            {},
            statusText(outcomeKind(x.result), OUTCOME_LABEL[x.result]),
            h("span", { class: "perf-result-label" }, x.label),
            x.result === "changed" ? h("span", { class: "dim small" }, `${x.fromText} → ${x.toText}`) : h("span", { class: "dim small" }, x.reason),
          ),
        ),
      ),
    );
  if (r.needsAdmin) parts.push(h("div", { class: "small" }, "Einiges geht nur mit Adminrechten: ", needsAdmin()));
  if (r.relogin) parts.push(h("p", { class: "dim" }, "Manches wirkt erst nach erneuter Anmeldung. Sys-Conf meldet dich nicht ab."));
  return h("div", { class: "perf-result-view" }, ...parts);
}

/**
 * Vorschau öffnen. Nichts wird geändert, bis man im Sheet [Anwenden] klickt.
 * `onDone` läuft beim Schliessen (die Seite liest dann neu).
 */
export function openPlanSheet(request: PlanRequest, onDone: (applied: boolean) => void): void {
  // Meldungen am Ende gehören dem Modul, aus dem das Sheet kam (Leistung oder Einrichten)
  const owner = nav.current() ?? undefined;
  let applied = false;
  const shell = openShell("gauge", "Änderungen anwenden", () => onDone(applied));
  const { main } = shell;
  const closeBtn = (label = "Schliessen", primary = false) => tbutton(label, { primary, onclick: () => shell.close() });

  const showError = (title: string, err: unknown) => {
    shell.busy(false);
    replaceChildren(main, h("div", { class: "sheet-title" }, title), h("p", { class: "tag-err" }, errorText(err)), h("div", { class: "dialog-actions" }, closeBtn("Schliessen", true)));
  };

  const preview = async (req: PlanRequest) => {
    replaceChildren(main, h("div", { class: "sheet-title" }, req.restore ? "Das wird zurückgesetzt" : "Das wird geändert"), h("p", { class: "dim" }, "Vorschau wird erstellt …"));
    let plan: Plan;
    try {
      plan = await backend.perfPlan(req);
    } catch (e) {
      return showError("Vorschau nicht möglich", e);
    }
    const apply = tbutton("Anwenden", { primary: true, onclick: () => void run(plan) });
    apply.disabled = plan.changes === 0;
    const cancel = closeBtn("Abbrechen");
    replaceChildren(
      main,
      h("div", { class: "sheet-title" }, plan.restore ? "Das wird zurückgesetzt" : "Das wird geändert"),
      plan.restore ? h("p", {}, plan.label) : null,
      planPreview(plan),
      h("p", { class: "dim small" }, "Vorher sichert Sys-Conf alle Einstellungen, die es verwaltet – du kannst alles rückgängig machen."),
      h("div", { class: "dialog-actions" }, cancel, apply),
    );
    (plan.changes ? apply : cancel).focus();
  };

  const run = async (plan: Plan) => {
    shell.busy(true);
    const bar = progress(0, { label: "Fortschritt" });
    const fill = bar.querySelector(".progress-fill") as HTMLElement;
    const line = h("span", { class: "dim small" }, "Sicherung wird angelegt …");
    const stop = tbutton("Anhalten", { onclick: () => void backend.perfCancel().then(() => (line.textContent = "Wird nach der laufenden Einstellung angehalten …")), title: "Keine weiteren Einstellungen ändern" });
    replaceChildren(main, h("div", { class: "sheet-title" }, plan.restore ? "Wird zurückgesetzt …" : "Wird angewendet …"), h("div", { class: "report-progress" }, bar, line), h("div", { class: "dialog-actions" }, stop));
    const off = events.perfProgress.on((p) => {
      fill.style.width = `${Math.round((p.done / Math.max(1, p.total)) * 100)}%`;
      line.textContent = `${p.done} von ${p.total}`;
    });
    let result: ApplyResult;
    try {
      result = await backend.perfApply(plan.id);
    } catch (e) {
      off();
      status(errorText(e), "error");
      return showError("Nicht angewendet", e);
    } finally {
      off();
    }
    applied = applied || result.changed > 0 || !!result.snapshotId;
    shell.busy(false);
    status(`${result.label}: ${outcomeSummary(result)}`, result.failed ? "error" : "ok", owner);
    const undo = result.snapshotId ? tbutton("Rückgängig", { icon: "back", onclick: () => void preview(restoreRequest(result.snapshotId)), title: "Alles wieder so wie vor dieser Änderung (mit Vorschau)" }) : null;
    const done = closeBtn("Fertig", true);
    replaceChildren(main, h("div", { class: "perf-result-head" }, h("div", { class: "sheet-title" }, result.label), undo), resultView(result), h("div", { class: "dialog-actions" }, done));
    done.focus();
  };

  void preview(request);
}

/** Verlauf: die letzten Snapshots DIESES Geräts/Benutzers mit [Wiederherstellen …]. */
export function historyContent(hist: HistoryInfo, onRestore?: (id: string) => void): HTMLElement {
  const parts: Child[] = [h("p", { class: "dim" }, HISTORY_HELP)];
  if (hist.notice) parts.push(h("p", { class: "warn-text" }, hist.notice));
  if (!hist.entries.length) parts.push(h("p", {}, "Noch keine Änderungen durch Sys-Conf auf diesem Gerät."));
  else
    parts.push(
      h(
        "ul",
        { class: "perf-history" },
        ...hist.entries.map((e, i) =>
          h(
            "li",
            {},
            h("span", { class: "perf-hist-when" }, fmtDateTime(e.at)),
            h("span", { class: "perf-hist-label" }, e.label, i === 0 ? h("span", { class: "dim small" }, " (zuletzt)") : null),
            tbutton("Wiederherstellen …", { small: true, onclick: () => onRestore?.(e.id), title: `Zustand vor „${e.label}“ wiederherstellen (mit Vorschau)` }),
          ),
        ),
      ),
    );
  if (hist.hiddenForeign)
    parts.push(h("p", { class: "dim small" }, `${hist.hiddenForeign} ${hist.hiddenForeign === 1 ? "Eintrag stammt" : "Einträge stammen"} von einem anderen PC oder Benutzer und ${hist.hiddenForeign === 1 ? "wird" : "werden"} hier nicht angezeigt (nie wiederherstellbar).`));
  return h("div", { class: "perf-history-view" }, ...parts);
}

export function openHistorySheet(hist: HistoryInfo, onRestore: (id: string) => void): void {
  const shell = openShell("refresh", "Verlauf", () => {});
  const done = tbutton("Schliessen", { primary: true, onclick: () => shell.close() });
  replaceChildren(
    shell.main,
    h("div", { class: "sheet-title" }, "Verlauf"),
    historyContent(hist, (id) => {
      shell.close();
      onRestore(id);
    }),
    h("div", { class: "dialog-actions" }, done),
  );
  done.focus();
}
