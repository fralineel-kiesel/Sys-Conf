# Screenshots v0.9.0 (Etappe 7)

Mock-Modus (`npm run dev`, nur Testdaten – keine echten Geräte, Namen oder Seriennummern), Chromium headless,
`deviceScaleFactor` 1. Grössen in CSS-Pixeln: **1100 × 680**, **1366 × 728**, **1646 × 981**.
Gemessen bei jedem Bild: keine verschachtelte `.view`, kein ungewollter waagrechter Überlauf, kein Scrollbalken am Fenster.

| Datei | Seite / Mock-Parameter |
|---|---|
| `overview-*`, `infos-system-*`, `temps-*`, `net-*`, `power-*` | unveränderte Module zum Vergleich (Standard-Mock) |
| `checks-*` | Checks nach „Prüfung starten“ mit Reparatur-Knöpfen in „Was tun“ (`?checks=bad&admin=1`) |
| `checks-repairs-*` | Checks, Karte **Reparaturen** aufgeklappt |
| `repair-temp-sheet-1366x728`, `repair-firewall-sheet-1366x728`, `repair-sysfiles-sheet-1366x728` | die drei Reparatur-Sheets vor der Bestätigung |
| `setup-programs-browser-*` | Einrichten → Programme mit aufgeklappter Gruppe **Browser** |
| `settings-update-*` | Einstellungen → Updates, neue Version gefunden (`?update=new`) |
| `settings-update-done-1366x728` | nach dem Download (Prüfsumme stimmt, Anleitung zum Installieren) |
| `settings-uninstall-*` | Einstellungen ganz unten: Karte **Sys-Conf entfernen** |
| `uninstall-sheet-*` | Sheet „Sys-Conf entfernen?“, installiert, PawnIO von Sys-Conf installiert |
| `compact-net-380x260` | Kompaktansicht Netz (aus dem Modul Netz) |
| `compact-temps-380x280` | Kompaktansicht Temps (aus dem Modul Temps, `?admin=1&pawnio=ready`) |

Hinweis: In den älteren Ordnern `v0.6.0/` und `v0.7.0/` zeigt Infos → System noch den damaligen Mock-Kontonamen;
die Testdaten heissen seit v0.9.0 neutral „Muster“.
