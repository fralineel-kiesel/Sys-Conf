// Infos → Software: installierte Programme aus den Uninstall-Schlüsseln.
// Live-Filter, Sortierung per Klick auf den Spaltenkopf, höchstens 500 Zeilen.
import { fmtDate, fmtNumber } from "../../format";
import { info } from "../../infostore";
import { filterPrograms, SOFTWARE_MAX_ROWS, sortPrograms, sourceLabel, type SoftwareSortKey } from "../../infoutil";
import type { Program } from "../../infotypes";
import { h, prefs, replaceChildren } from "../../ui/dom";
import { checkbox, copyable, searchField, table, type Column } from "../../ui/widgets";
import { lazyTab, type TabView } from "./common";

export interface SoftwareView extends TabView {
  /** Filter setzen (Befehlspalette „software <Text>“) */
  setFilter(text: string): void;
}

export function createSoftware(): SoftwareView {
  const search = searchField("Programm, Version, Hersteller …", "Programme filtern");
  search.el.classList.add("search-wide");
  let showHidden = prefs.get("softwareHidden", "0") === "1";
  let sortKey: SoftwareSortKey = "name";
  let sortDir: "asc" | "desc" = "asc";
  const hiddenBox = checkbox("Updates und Systemkomponenten anzeigen", showHidden, (v) => {
    showHidden = v;
    prefs.set("softwareHidden", v ? "1" : "0");
    renderTable();
  });
  const count = h("span", { class: "dim" });
  const tableBox = h("div", {});
  const body = h(
    "div",
    { class: "stack" },
    h("div", { class: "toolbar" }, search.el, hiddenBox, count),
    tableBox,
    h("p", { class: "info-note" }, "Microsoft-Store-Apps sind in dieser Liste nicht enthalten."),
  );
  const el = h("div", { class: "subview", "data-view": "info-software" }, body);

  const sortBy = (key: SoftwareSortKey) => {
    if (sortKey === key) sortDir = sortDir === "asc" ? "desc" : "asc";
    else {
      sortKey = key;
      sortDir = key === "date" ? "desc" : "asc"; // neueste zuerst
    }
    renderTable();
  };
  const col = (title: string, key: SoftwareSortKey, width: string, cell: (p: Program) => Node | string): Column<Program> => ({
    title,
    width,
    cell,
    onSort: () => sortBy(key),
    sorted: sortKey === key ? sortDir : undefined,
  });
  const dash = () => h("span", { class: "dim" }, "–");

  function renderTable(): void {
    const all = info.get("software");
    if (!all) return;
    const visibleTotal = all.filter((p) => showHidden || !p.hidden).length;
    const rows = sortPrograms(filterPrograms(all, search.input.value, showHidden), sortKey, sortDir);
    const shown = rows.slice(0, SOFTWARE_MAX_ROWS);
    count.textContent = search.input.value.trim()
      ? `${fmtNumber(rows.length)} von ${fmtNumber(visibleTotal)} Programmen`
      : `${fmtNumber(visibleTotal)} ${visibleTotal === 1 ? "Programm" : "Programme"}`;
    replaceChildren(
      tableBox,
      table(
        [
          col("Name", "name", "minmax(0, 2.4fr)", (p) => copyable(p.name)),
          col("Version", "version", "minmax(0, 1fr)", (p) => (p.version ? copyable(p.version, p.version, { breakable: true }) : dash())),
          col("Hersteller", "publisher", "minmax(0, 1.5fr)", (p) => p.publisher ?? dash()),
          col("Installiert am", "date", "minmax(0, 0.9fr)", (p) => (p.installDate ? fmtDate(p.installDate) : dash())),
          col("Quelle", "source", "minmax(0, 1fr)", (p) => h("span", { class: "dim" }, sourceLabel(p.source))),
        ],
        shown,
        all.length ? "Keine Programme für diesen Filter." : "Keine Programme gefunden.",
      ),
      rows.length > SOFTWARE_MAX_ROWS
        ? h("p", { class: "info-note tag-warn" }, `Es werden nur die ersten ${SOFTWARE_MAX_ROWS} von ${fmtNumber(rows.length)} Programmen angezeigt – bitte den Filter verwenden.`)
        : null,
    );
  }

  search.input.addEventListener("input", () => renderTable());
  search.input.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && search.input.value) {
      e.stopPropagation();
      search.input.value = "";
      renderTable();
    }
  });

  const tab = lazyTab("software", () => renderTable(), tableBox);
  return {
    el,
    ...tab,
    setFilter(text) {
      search.input.value = text;
      renderTable();
      search.input.focus();
    },
  };
}
