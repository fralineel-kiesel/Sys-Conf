# Screenshots v0.7.0 (Etappe 6)

Mock-Modus (`npm run dev`, nur Testdaten), Chromium headless, `deviceScaleFactor` 1.
Grössen in CSS-Pixeln: **1100 × 680**, **1366 × 728**, **1646 × 981** (= dein Fenster bei 175 % Skalierung).

| Datei | Seite / Mock-Parameter |
|---|---|
| `overview-*` | Übersicht, Standard (Laptop mit Akku, ohne Adminrechte, PawnIO fehlt) |
| `overview-no-battery-admin-*` | Übersicht ohne Akku, mit Adminrechten und PawnIO (`?battery=none&admin=1&pawnio=ready`) |
| `infos-system-*`, `infos-drives-*` | Infos → System / Laufwerke (`?serial=long`: lange Seriennummern, zwei Laufwerke) |
| `temps-*`, `net-*`, `checks-*`, `power-*`, `settings-*` | übrige Module mit gemeinsamem Kopf und Raster |
| `setup-apps-*`, `setup-programs-*` | Einrichten → Apps entfernen / Programme |
| `setup-programs-hand-*` | Einrichten → Programme, unten „Von Hand installieren“ (`?admin=1`) |
| `vorlage-1180x760.png` | die Design-Vorlage `docs/design/uebersicht-mockup.html`, gerendert zum Vergleich |

Vorher-Bilder (v0.6.0, 1366 × 728): `../v0.6.0/`.
