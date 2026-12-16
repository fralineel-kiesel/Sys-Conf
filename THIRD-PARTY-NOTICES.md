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

### Rust-Crates (in `sys-conf.exe` gelinkt)

Direkt eingebunden: `tauri` (Feature `tray-icon`), `serde`, `serde_json`, `windows-sys` sowie
`windows` und `windows-core` (Microsoft, MIT OR Apache-2.0). Diese ziehen weitere Crates nach.
Die folgende Liste nennt alle Crates, die für das Ziel `x86_64-pc-windows-msvc` als normale
Abhängigkeit erreichbar sind (ohne Build-Skripte und Proc-Makros), gruppiert nach der Lizenzangabe
im jeweiligen Paket. Sie ist eine Obergrenze: Teile davon landen je nach Feature gar nicht in der
exe. Genaue Versionen stehen in `src-tauri/Cargo.lock`, die Lizenztexte in den Paketen auf
https://crates.io. Stand: v0.9.0, erzeugt mit `cargo metadata --filter-platform x86_64-pc-windows-msvc`.

- **MIT OR Apache-2.0:** `anyhow`, `base64`, `bit-set`, `bit-vec`, `bitflags`, `bs58`, `camino`, `cargo-platform`, `cfg-if`, `chrono`, `cookie`, `crossbeam-channel`, `crossbeam-utils`, `ctor`, `deranged`, `dirs`, `dirs-sys`, `dtoa`, `dyn-clone`, `equivalent`, `erased-serde`, `fnv`, `form_urlencoded`, `getrandom`, `glob`, `hashbrown`, `heck`, `hex`, `html5ever`, `http`, `idna`, `idna_adapter`, `indexmap`, `itoa`, `json-patch`, `jsonptr`, `keyboard-types`, `libc`, `lock_api`, `log`, `markup5ever`, `mime`, `muda`, `num-conv`, `num-traits`, `once_cell`, `parking_lot`, `parking_lot_core`, `percent-encoding`, `pin-project-lite`, `powerfmt`, `proc-macro2`, `quote`, `ref-cast`, `regex`, `regex-automata`, `regex-syntax`, `rustc-hash`, `scopeguard`, `semver`, `serde`, `serde-untagged`, `serde_core`, `serde_json`, `serde_spanned`, `serde_with`, `serialize-to-javascript`, `servo_arc`, `siphasher`, `smallvec`, `socket2`, `softbuffer`, `stable_deref_trait`, `string_cache`, `tauri`, `tauri-runtime`, `tauri-runtime-wry`, `tauri-utils`, `tendril`, `thiserror`, `time`, `time-core`, `toml`, `toml_datetime`, `toml_parser`, `toml_writer`, `tray-icon`, `typeid`, `unicode-segmentation`, `url`, `utf8_iter`, `utf_types`, `uuid`, `web-time`, `web_atoms`, `window-vibrancy`, `windows`, `windows-collections`, `windows-core`, `windows-future`, `windows-link`, `windows-numerics`, `windows-result`, `windows-strings`, `windows-sys`, `windows-threading`, `windows-version`, `wry`
- **MIT:** `bytes`, `cargo_metadata`, `cfb`, `derive_more`, `dom_query`, `infer`, `mio`, `new_debug_unreachable`, `phf`, `phf_shared`, `plist`, `precomputed-hash`, `quick-xml`, `schemars`, `tokio`, `tracing`, `tracing-core`, `urlpattern`, `webview2-com`, `webview2-com-sys`, `winnow`, `zmij`
- **Unicode-3.0:** `icu_collections`, `icu_locale_core`, `icu_normalizer`, `icu_normalizer_data`, `icu_properties`, `icu_properties_data`, `icu_provider`, `litemap`, `potential_utf`, `tinystr`, `writeable`, `yoke`, `zerofrom`, `zerotrie`, `zerovec`
- **Unlicense OR MIT:** `aho-corasick`, `jiff`, `jiff-core`, `jiff-tzdb`, `jiff-tzdb-platform`, `memchr`, `same-file`, `walkdir`, `winapi-util`
- **MPL-2.0:** `cssparser`, `dtoa-short`, `option-ext`, `selectors`
- **BSD-3-Clause:** `alloc-no-stdlib`, `alloc-stdlib`
- **(MIT OR Apache-2.0) AND Unicode-3.0:** `unicode-ident`
- **Apache-2.0:** `tao`
- **Apache-2.0 AND MIT:** `dpi`
- **BSD-3-Clause AND MIT:** `brotli`
- **BSD-3-Clause OR MIT:** `brotli-decompressor`
- **CC0-1.0 OR MIT-0 OR Apache-2.0:** `dunce`
- **MIT OR Apache-2.0 OR Zlib:** `raw-window-handle`
- **Zlib:** `foldhash`
- **Zlib OR Apache-2.0 OR MIT:** `tinyvec`

Bei Mehrfach-Lizenzen („OR“) nutzt Sys-Conf die Pakete unter der MIT-Lizenz, wo sie angeboten wird.
Die MPL-2.0-Pakete (`cssparser`, `selectors`, `dtoa-short`, `option-ext`) sind unverändert; ihr
Quelltext liegt auf https://crates.io.

### npm-Paket (im Frontend gebündelt)

- `@tauri-apps/api` – Apache-2.0 OR MIT. Vite und TypeScript werden nur zum Bauen benutzt und
  sind nicht im Ergebnis enthalten (ausser wenigen Zeilen Lade-Code von Vite für `modulepreload`, MIT).

### Schrift und Icons

- Keine Schriftdateien: Sys-Conf nutzt die auf dem PC vorhandenen Schriften (unter Windows
  „Lucida Sans Unicode“ bzw. „Segoe UI“). Alle Icons sind eigene, einfache SVGs (`src/ui/icons.ts`), das Logo ist ein
  eigener Platzhalter (`assets/logo.svg`).

## Im Installer enthalten (`…_x64-setup.exe`)

- **NSIS** (Nullsoft Scriptable Install System, https://nsis.sourceforge.io) – der Installer wird
  von Tauri mit NSIS gebaut. Lizenz: zlib/libpng; einzelne Teile unter bzip2- bzw. CPL-Lizenz
  (siehe https://nsis.sourceforge.io/License).
- **Tauri-NSIS-Vorlage und -Plugins** (`nsis_tauri_utils`) – MIT OR Apache-2.0.
- **WebView2:** Der Installer enthält die WebView2 Runtime **nicht**. Fehlt sie, lädt er beim
  Installieren den offiziellen Bootstrapper von Microsoft (`webviewInstallMode: downloadBootstrapper`).
  Die Runtime steht unter den Lizenzbedingungen von Microsoft.

## Nur auf ausdrücklichen Klick heruntergeladen (nicht enthalten)

### PawnIO (Treiber und Installer)

- **Herausgeber:** namazso – https://pawnio.eu
- **Installer:** `PawnIO_setup.exe` 2.2.0 von https://github.com/namazso/PawnIO.Setup
  (Lizenzangabe im winget-Manifest: „Proprietary (Freeware)“).
- **Treiber:** GNU GPL 2.0 oder später, mit einer Ausnahme für unabhängige Programme, die
  nur über die IOCTL-Schnittstelle mit PawnIO sprechen (so wie Sys-Conf).
- Sys-Conf verteilt weder Treiber noch Installer, sondern lädt den offiziellen Installer
  herunter, prüft SHA-256 und Signatur und startet ihn mit Zustimmung des Benutzers.

## Windows-Werkzeuge, die Sys-Conf aufruft (nicht enthalten)

- **winget** (Windows-Paket-Manager, Teil des „App Installer“ von Microsoft) – nur auf Klick im
  Modul Einrichten. Die Programme, die winget installiert, kommen von ihren Herstellern und stehen
  unter deren Lizenzen; ohne das Häkchen für die Lizenzbedingungen stimmt Sys-Conf nichts zu.
- **`Dism.exe` und `sfc.exe`** (Windows) – nur auf Klick in Checks → Reparaturen.
- Weitere Programme aus `%SystemRoot%\System32` (z. B. `ping.exe`, `netsh.exe`, `tracert.exe`)
  im Modul Netz. Alle gehören zu Windows und werden nicht mitgeliefert.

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
