# Drittanbieter-Hinweise

Sys-Conf selbst bindet nur wenige fremde Bausteine ein. Hier steht, was mitgeliefert, was nur
auf Klick geladen und was lediglich als Quelle für Formeln benutzt wird.

## In der exe enthalten

### PawnIO-Module `IntelMSR.bin` und `AMDFamily17.bin`

- **Herkunft:** https://github.com/namazso/PawnIO.Modules, Release `0.2.12`
  (`release_0_2_12.zip`), unverändert. Prüfsummen: `src-tauri/pawnio-modules/README.md`.
- **Lizenz:** GNU Lesser General Public License 2.1 – Volltext in
  `src-tauri/pawnio-modules/COPYING`.
- **Quelltext:** `IntelMSR.p` und `AMDFamily17.p` im genannten Repository (Tag `0.2.12`).
- **Zweck:** Signierte Module, die der PawnIO-Treiber ausführt. Sys-Conf ruft nur die
  Lesefunktionen `ioctl_read_msr` bzw. `ioctl_read_smn` für fest eingetragene
  Temperatur-Register auf. Ohne installiertes PawnIO werden sie nie benutzt.

### Rust-Crates und npm-Pakete

Tauri, serde, serde_json, windows-sys (Rust) sowie die Tauri-JS-API (npm) – jeweils unter
MIT- bzw. Apache-2.0-Lizenz (siehe die Lizenzangaben der Pakete in `Cargo.lock` /
`package-lock.json`).

## Nur auf ausdrücklichen Klick heruntergeladen (nicht enthalten)

### PawnIO (Treiber und Installer)

- **Herausgeber:** namazso – https://pawnio.eu
- **Installer:** `PawnIO_setup.exe` 2.2.0 von https://github.com/namazso/PawnIO.Setup
  (Lizenzangabe im winget-Manifest: „Proprietary (Freeware)“).
- **Treiber:** GNU GPL 2.0 oder später, mit einer Ausnahme für unabhängige Programme, die
  nur über die IOCTL-Schnittstelle mit PawnIO sprechen (so wie Sys-Conf).
- Sys-Conf verteilt weder Treiber noch Installer, sondern lädt den offiziellen Installer
  herunter, prüft SHA-256 und Signatur und startet ihn mit Zustimmung des Benutzers.

## Vom Grafiktreiber geladen (nicht enthalten)

- **NVIDIA Management Library (`nvml.dll`)** – gehört zum installierten NVIDIA-Treiber und
  wird zur Laufzeit aus dem Systemordner geladen, wenn vorhanden. Nicht mitgeliefert.

## Nur als Quelle benutzt (kein Code übernommen)

- **Intel® 64 and IA-32 Architectures Software Developer's Manual, Vol. 4** – Bedeutung von
  IA32_TEMPERATURE_TARGET, IA32_THERM_STATUS und IA32_PACKAGE_THERM_STATUS.
- **LibreHardwareMonitor** (https://github.com/LibreHardwareMonitor/LibreHardwareMonitor,
  MPL-2.0) – Umrechnung der Intel- und AMD-Register und Ansprache von PawnIO über IOCTL als
  Vergleich; Sys-Conf enthält keinen Code daraus.
- **Linux `drivers/hwmon/k10temp.c`** – Bedeutung der AMD-Bits (−49 °C-Bereich) und die
  Tabelle bekannter Tctl-Versätze (Fakten, kein Code übernommen).
