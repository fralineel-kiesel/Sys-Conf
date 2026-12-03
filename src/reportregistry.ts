// Anmeldestelle für Berichtsabschnitte. Jedes Modul meldet hier seine Abschnitte an
// (wie Befehle in registry.ts) – der Exporter (report.ts) und der Dialog
// (ui/reportdialog.ts) kennen keine Module. Etappe 2/3 hängen so Temperaturen und
// Check-Ergebnisse ein, ohne den Exporter zu ändern:
//
//   registerReportSection({
//     id: "temps", title: "Temperaturen", order: 35, defaultOn: true,
//     build: async () => tempsSection(await loadTemps()),
//   });
import type { ReportSection } from "./report";

export interface ReportProvider {
  /** gleich wie ReportSection.id */
  id: string;
  /** Text der Checkbox */
  title: string;
  /** Reihenfolge im Bericht (klein = weiter oben) */
  order: number;
  /** im Dialog standardmässig angehakt */
  defaultOn: boolean;
  /** Gibt es den Abschnitt auf diesem Gerät? (z. B. Akku) – Standard: ja */
  available?(): Promise<boolean>;
  /** Daten (nach)laden und den Abschnitt bauen */
  build(): Promise<ReportSection>;
}

const providers = new Map<string, ReportProvider>();

export function registerReportSection(p: ReportProvider): void {
  providers.set(p.id, p);
}

export function reportProviders(): ReportProvider[] {
  return [...providers.values()].sort((a, b) => a.order - b.order);
}
