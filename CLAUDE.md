# CLAUDE.md – Projektkontext Sys-Conf

## Ziel
Sys-Conf ist ein „Schweizer Taschenmesser“ für die Arbeit an Windows-PCs: hauptsächlich **Firmen-Laptops,
schwache Desktops und Mini-PCs**, meist Intel, aber auch AMD. **Keine** Gaming-PCs, keine Server.
Die App ist portabel, schnell und leicht. Hervorgegangen aus **Net-Conf** (Netzwerk-Helfer), dessen
Funktionen komplett im Modul „Netz“ stecken.

Der Entwickler (Lino) ist Informatik-Lehrling (Systemtechnik), kein Rust-Profi:
**Entscheidungen kurz erklären**, nicht-offensichtlichen Code **auf Deutsch** kommentieren.
Lino testet auf echtem Windows, macht Reviews und merged die PRs.

## Module und Etappenplan
| Modul | Inhalt | Etappe |
|---|---|---|
| Übersicht | Dashboard mit den wichtigsten Infos aus allen Modulen | 0 (Gerüst), 1 (System/Speicher/Akku), 2 (Temperaturen), 3 (Letzte Checks), 4 (Leistung) – wird laufend ergänzt |
| Netz | alle Funktionen von Net-Conf | **0 (fertig)** |
| Infos | Hard- und Software, Seriennummer, Akkuzustand, Bericht-Export | **1 (fertig)** |
| Temps | CPU-Temperatur (über PawnIO, optional per Knopfdruck installierbar), GPU, SSD; SMART-Details in Infos | **2 (fertig)** |
| Checks | Diagnose mit Ampel, Erklärung und „Was tun“, Kühlungs-Check | **3 (fertig)** |
| Leistung | Modi, Energie, visuelle Effekte, Autostart, Windows-Extras – mit Snapshot und Rückgängig | **4 (fertig)** |
| Einrichten | Apps entfernen, Einstellungen & Datenschutz, Programme über winget, Windows Update anstossen, Presets | **5 (fertig)** |
| (alle) | Design und Layout: gemeinsames Seitenraster, Übersicht neu angeordnet, Einrichten aufgeräumt, Laufwerke-Fix, weitere Programme, „Von Hand installieren“ | **6 (fertig, v0.7.0)** |
| Netz | Fehlerbehebung: verschachtelte `.view` machten 16 von 17 Netz-Ansichten 0 px breit → `.view-group`, Test, Screenshots aller Reiter | **6.5 (fertig, v0.7.1)** |
| (alle) | Finale: Browser-Gruppe in Einrichten, Temps im Kompaktmodus, Update-Download, Sys-Conf entfernen, drei Reparaturen in Checks, Release-Vorbereitung (README, Workflow, Notices) | **7 (fertig, v0.9.0)** |

- **Pro Etappe nur das Modul der Etappe bauen** – keine Funktionen späterer Etappen vorziehen.
- Module stehen in `src/modules.ts` (Reihenfolge = Seitenleiste = Strg+1…7, `stage`, Ein-Satz-Beschreibung).
  Ein noch nicht gebautes Modul zeigt `views/placeholder.ts` („Kommt in Etappe X“).
- Übersicht: Kopf (Gerätename, EINE Unterzeile „Modell · Windows-Ausgabe und -Version · Seriennr.“, Build im Tooltip)
  + sieben Karten im Raster (`views/overview.ts`, Anordnung in `overviewutil.ts`, siehe „Design-Regeln“).
  Karten füllen sich einzeln aus dem Zwischenspeicher (`infostore.ts`), sobald die Übersicht sichtbar ist.
  Neue Karten nur mit Begründung im PR.

## Stack
- **Tauri v2** (Rust-Backend), Vite, **TypeScript ohne Framework** (kein React/Vue/Angular).
- Rust-Crates bewusst minimal: `tauri` (Feature `tray-icon`), `serde`, `serde_json`, `windows-sys` (nur Windows).
  SHA-256 ist selbst geschrieben (`sha256.rs`, NIST-Testvektoren); der PawnIO-Download läuft über WinHTTP (windows-sys).
  Kein Dialog-Plugin: der Speichern-Dialog (Bericht) ist `GetSaveFileNameW` über windows-sys.
  **Kein HTTP-/TLS-Crate:** Die öffentliche IP fragt das WebView per `fetch` ab (CSP `connect-src` nur ipify).
  Im Backend über WinHTTP (windows-sys, `http.rs`: nur https, Host-Allowlist, Weiterleitungen selbst geprüft, Grössengrenze):
  der PawnIO-Installer und – seit Etappe 7 – Update-Check und Update-Download (`update.rs`, Regel 24).
  Kein Opener-/Autostart-Plugin: Browser/Explorer öffnen (ShellExecuteW) und Registry (`winreg.rs`) über windows-sys.
  **Etappe 5:** zusätzlich `windows` 0.62 (nur Windows; Features `ApplicationModel`, `Foundation`, `Foundation_Collections`,
  `Management_Deployment`, `Win32_System_Com`, `Win32_System_UpdateAgent`, `Win32_System_Variant`) und `windows-core` 0.62
  (für `#[implement]`) – für WinRT `PackageManager` und die COM-API des Windows Update Agent, was mit windows-sys nicht
  bequem geht. Dieselbe Version bringen Tauri/WebView2 schon mit.
  **Etappe 6:** beim selben Crate zusätzlich die Features `Win32_UI_Shell` und `Win32_System_Ole` – für das Öffnen
  von Webseiten ohne Adminrechte über die Desktop-Shell (`links.rs`, Regel 21). Keine neue Abhängigkeit.
  **Etappe 7:** beim Crate `windows` zusätzlich `Win32_NetworkManagement_WindowsFirewall` (COM `INetFwPolicy2` für die
  Reparatur „Firewall einschalten“, Regel 22), bei `windows-sys` zusätzlich `Win32_System_RemoteDesktop`
  (`WTSQuerySessionInformationW`: angemeldetes Konto der Sitzung). Keine neue Abhängigkeit.
  Neue Abhängigkeiten nur mit gutem Grund und Begründung im PR.
- Ziel: **kleine .exe, wenig RAM, Start < 1 s**, keine unnötigen Abhängigkeiten, keine Web-Fonts (offline!).

## Sprache
- UI auf **Deutsch in Schweizer Rechtschreibung: „ss“ statt „ß“** (Strasse, schliessen, grösser).
- Code-Kommentare Deutsch, Bezeichner Englisch. Commits: klein, englisch, sprechend.

## WICHTIG: Build & Test
- Claude läuft in einer Linux-Cloud-Umgebung und kann die App **nicht auf Windows starten**.
- Der echte Build läuft **nur in GitHub Actions** (`.github/workflows/build.yml`, `windows-latest`):
  Artifacts `Sys-Conf-portable` (portables ZIP + exe) und `Sys-Conf-Installer`. Fehlerlogs fügt Lino ein → beheben.
- Lokal prüfbar (vor jedem PR alle vier grün):
  - `npm run build` – Typecheck + Frontend-Build
  - `npm test` – Tests (`scripts/*.test.ts`, Node ≥ 22, ohne Test-Framework): Graph-Skalen, Health-Bewertung,
    Phase-4b-Helfer, Subnetz-Rechner, **Design-System** (`design.test.ts`: alle Farben nur in `:root`, Kontraste,
    keine Blur/Animationen), Fuzzy-Suche, Update-Vergleich, Werte-Umbruch + de-CH-Formate (`format.test.ts`),
    Infos-Logik (`infos.test.ts`: Schwellen, Software-Filter/-Sortierung), **Bericht** (`report.test.ts`: Escaping,
    „nicht verfügbar“, Abschnittsauswahl, Datenschutz), **Temps** (`temps.test.ts`: Schwellen Rust ↔ TS gleich,
    Takt/Fälligkeit, Verlauf/Sparkline, SMART-Texte, Berichtsabschnitt, PawnIO-Texte/-Zustände),
    **Checks** (`checks.test.ts`: Zusammenfassung/Zählregel Windows 11, Sortieren/Einklappen, Übersicht, Bericht „Prüfungen“,
    Öffnen-IDs/Gruppen/Schwellen/Kühlungs-Phasen TS ↔ Rust gleich, „ss“ statt „ß“),
    **Leistung** (`perf.test.ts`: Zeilen/uiGroup, Vormerken, Modus vormerken, Verlauf/Ergebnis-Texte, Bericht „Leistung &
    Einstellungen“ ohne Argumente, Zeitlimits/Effekt-Tabellen Mock ↔ Rust gleich, „ss“ statt „ß“),
    **Einrichten** (`setup.test.ts`: Vormerken, Preset übernehmen, Gruppen-Sperren im Sheet, Ergebnis-Texte, Updates-Anzeige
    de-CH, Bericht „Einrichtung“ mit Escaping, ID-Regel TS ↔ Rust, Apps/Programme/Einstellungs-IDs Mock ↔ Rust gleich,
    jede ID in `docs/einrichten-quellen.md`, „ss“ statt „ß“),
    **Etappe 6** (`stage6.test.ts`: Statusmeldungen beim Modulwechsel, Zeitlimit der Laufwerks-Gesundheit, Kartenanordnung
    mit/ohne Akku in 3 und 4 Spalten, Zeilen der Karte „Letzte Checks“, Temperaturbalken, SMART-Status, neue Programm-IDs,
    Link-Liste TS ↔ Rust ohne Adressen im Frontend, „Von Hand“ nie im Preset),
    **Etappe 7** (`stage7.test.ts`: Browser-IDs + Herstellerseiten TS ↔ Rust, Firefox-Alias in Presets, Text für 0x8A150011,
    Kompaktansicht (Ansicht je Modul, kein Polling versteckt/minimiert, Grössen TS ↔ Rust, Temperaturzeilen), Update-Texte
    je Modus, Sys-Conf entfernen (Knopf-Texte, Zeilen, „bleibt“), Reparaturen (Befund ↔ Reparatur TS ↔ Rust, Temp-Regel,
    Firewall-Texte, DISM/SFC-Befehle gleich wie Rust, Ausgabe-Puffer), „ss“ statt „ß“),
    **Layout** (`layout.test.ts`: keine Datei in einem Unterordner von `src/views/` vergibt die Klasse `view`,
    Netz-Bereiche sind `view-group`, `.view-group` ohne Auto-Ränder/Containment).
    Kein `constructor(private x)` in Modulen, die Node lädt (Strip-Modus). Importe zwischen solchen Modulen mit `.ts`-Endung.
  - `cd src-tauri && cargo test` – Rust-Tests (u. a. `paths` portabel ja/nein, `winver`, `webview2`, Validierung,
    Abläufe, DNS, config.json, Monitor, Subnetz, WoL, WLAN-XML, Traffic, IP-Profile, Release-URLs; Etappe 1:
    SMBIOS-Parser inkl. kaputter Tabellen, Platzhalter, CPU-Namen/Hybrid-Kerne, Laufwerkstyp, Akkuzustand,
    Uninstall-Filter/Zusammenführen, Bericht-Dateinamen/atomares Schreiben; Etappe 2: Schwellen/Einordnung, PDH-Zonen,
    NVMe-/ATA-SMART-Parser, GPU-Helfer, SHA-256, PawnIO-URL-Allowlist/Weiterleitungen/Exit-Codes/Zustände/
    Deinstallations-Befehl, CPU-Formeln Intel/AMD, CPUID, Tctl-Versatz, Prüfsummen der eingebetteten Module;
    Etappe 3: alle Schwellen inkl. Grenzen, Supporttabelle, Update-Filter (CBS), Absturz-Zusammenfassung, Win-11-CPU-Zuordnung,
    gerätegebundenes Ergebnis, unbekannte Öffnen-IDs, Zeitlimit/Panik eines Jobs, Kühlungs-Bewertung und Abbruchbedingungen;
    Etappe 4: Whitelist (IDs, erlaubte Orte), Planer (nichts zu tun, Richtlinie, Admin, fehlende Funktion, unerlaubte Werte),
    Modus-Tabellen und -Erkennung, Snapshot hin/zurück inkl. „nicht gesetzt“, kaputte/zu neue Datei, Gerätebindung,
    Verlauf max. 10, Abweichungen, Snapshot nicht schreibbar → keine Änderung, Zurücklesen, Abbrechen, StartupApproved-Kodierung,
    Hersteller bei rundll32-Einträgen; Etappe 5: Planer (nichts zu tun, Richtlinie, Admin, fehlende API, gemischte Gruppen,
    Reihenfolge), Ablauf (Snapshot zuerst, Häkchen, Snapshot scheitert, Anhalten), Whitelist, Negativliste, Auflösung
    ID → Paket, Fehlercodes beim Entfernen, winget-Argumente/ID-Regel/Exit-Codes/Ausgabe-Bereinigung, Preset-Parser und
    Dateinamen, Protokoll (200, kaputte Datei, Gerätebindung, keine Pfade), Updates-Einordnung/DECIMAL;
    Etappe 6: PowerShell-Ausgabe mit Zeitlimit, Link-Liste (unbekannte ID abgewiesen, nur https/Store), Link-IDs nie im Preset,
    neue Programme nicht im Beispiel-Preset).
    Unter Linux braucht das `libwebkit2gtk-4.1-dev` und `libayatana-appindicator3-dev`.
    `cargo test -- --ignored` macht echte DNS-Abfragen (braucht Netz).
  - `cd src-tauri && cargo clippy --target x86_64-pc-windows-msvc` – **typprüft den Windows-Code**
    (vorher `rustup target add x86_64-pc-windows-msvc`; Warnung „GNU compiler is not supported“ ist harmlos).
- `frontendDist` (`dist/`) muss existieren, bevor `cargo check` läuft → vorher `npm run build`.
- `npm run dev` – UI im Browser mit Mock-Daten (`src/mock*.ts`). URL-Parameter:
  `?gallery=1` **Galerie aller Bausteine** · `?admin=1` Adminrechte · `?win=10` Windows 10 22H2 ·
  `?portable=1` / `?portable=readonly` portabler Modus / Ordner schreibgeschützt ·
  `?fail=renew` Aktions-Schritte mit „renew“ scheitern · `?admin=1&fail=address` IP-Profil scheitert ·
  `?net=offline|apipa|nogateway|dnsfail|noicmp` Health-Fehlerfälle · `?wifi=none|multi|location` ·
  `?conns=many` (1200 Verbindungen) · `?update=new|private|offline|ratelimit` ·
  Infos: `?info=laptop|desktop|minipc|oem|partial` (Standard laptop) · `?battery=worn|none` · `?software=many` ·
  `?report=cancel|full` (Speichern abgebrochen / Datenträger voll; sonst lädt der Mock den Bericht herunter) ·
  Temps: `?temps=intel|amd|nvidia|hot|partial|none` (Standard intel) · `?smart=healthy|worn|none` ·
  `?pawnio=missing|ready|reboot|error|busy|foreign|admin` (Standard missing, bei `?temps=hot` ready) ·
  `?pawnio-local=1` (PawnIO_setup.exe neben der exe) · `?pawnio-fail=hash|uac|code` (Installation scheitert).
  Checks: `?checks=none|healthy|mixed|bad|noadmin|running` (Standard mixed; running = startet beim Öffnen) ·
  `?cooling=idle|running|good|warm|limit|blocked` (running braucht `?pawnio=ready&admin=1`) · `?win11=ready|no|unknown` ·
  `?ac=0` (Gerät auf Akku → Warnung im Start-Dialog des Kühlungs-Checks).
  Leistung: `?perf=win11|win10|custom|policy|history|partial|fail|drift` (Standard win11; win10 = kein Energiemodus →
  Plan-Rückfall; partial = Anwenden mit Teilerfolg; fail = Snapshot nicht schreibbar) · `?autostart=many|none|broken` ·
  `?extras=win10|win11`. Der Mock schreibt nichts, er verändert nur einen Speicher im Frontend.
  Einrichten: `?setup=win11|win10|nowinget|nostore|partial|fail|denied|policy|reboot|slow` (Standard win11; nowinget = winget fehlt,
  nostore = PackageManager fehlt, partial = Teilerfolg, fail = Snapshot nicht schreibbar, denied = Windows lehnt Entfernen ab,
  policy = Zeilen durch Richtlinie gesperrt, reboot = Neustart nötig/ausstehend, slow = lange Installation) ·
  `?updates=none|some|many|error|long` (Standard some) · `?preset=ok|bad|new|big` (was „Importieren …“ liefert).
  Etappe 6: `?serial=long` (zwei Laufwerke, Seriennummer ~40 Zeichen, langes Modell) · `?admin=1&links=fail`
  (Von Hand installieren: Öffnen über den Explorer scheitert → Adresse mit „Kopieren“).
  Etappe 7: `?update=new|download|badhash|nodigest|private|offline|ratelimit` (download = langsam, badhash = Prüfsumme falsch,
  nodigest = GitHub ohne Prüfsumme) · `?mode=installed|loose` (Installationsart; `?portable=1` = portabel) ·
  `?uninstall=installed|loose|portable|portable-ro|other|fail` (Sys-Conf entfernen; other = lose exe neben installiertem
  Sys-Conf, fail = PawnIO-Deinstallation abgebrochen → nichts entfernt; mit `?pawnio=missing|foreign`) ·
  `?repair=temp-empty|fw-policy|fw-third|fw-fail|dism-fail|slow` (Reparaturen; Firewall-Befund mit `?checks=bad`) ·
  `?account=other` (Sys-Conf läuft unter einem anderen Konto als dem angemeldeten).
  WLAN-Mock: Passwort mit „falsch“ = falsches Passwort, Netz „Hotspot-Handy“ = Zeitüberschreitung.
  Kompaktmodus im Browser = Kasten 380×260 bzw. Temps 380×280 (`body.compact-sim`, `compact-sim-temps`).
- Prüfen der Oberfläche: Screenshots im Mock-Modus mit Playwright (vorinstalliert, nur temporär, keine Projekt-Abhängigkeit),
  in **1100×680, 1366×728 und 1646×981** (Mindestfenster 900×600) – siehe „Design-Regeln“.

## Architektur
```
src-tauri/src/
  lib.rs       Tauri-Setup: WebView2-Prüfung, Hauptfenster selbst erzeugen (Datenordner!), Commands, Exit-Handler
  webview2.rs  Start-Prüfung WebView2 Runtime (Registry "pv" nach Microsoft-Doku) → MessageBox + Ende
  paths.rs     Datenordner: portabel (Sys-Conf-Daten neben der .exe) oder %APPDATA%\Sys-Conf, Rückfall, WebView2-Ordner
  winver.rs    Windows-Version: RtlGetVersion + Registry (DisplayVersion, EditionID, UBR), isWin11, supported
  system.rs    Hostname, Admin-Erkennung (Token-Elevation), Neustart via ShellExecuteW "runas"
  desktop.rs   Tray, Kompaktmodus, Autostart (HKCU\Run, nicht portabel), Release-Seite/Datenordner öffnen
  config.rs    config.json (Ordner aus paths.rs), atomar, .bak bei Defekt
  winreg.rs    Registry-Helfer (nur Windows): read_string, read_dword, set_string, delete_value
  links.rs     feste Liste der Webseiten/Store-Seiten (Regel 21), Öffnen nie mit Adminrechten (erhöht: über den Explorer)
  -- Etappe 7 --
  http.rs      WinHTTP-GET: nur https, Host-Allowlist, Weiterleitungen selbst prüfen, Grössengrenze, Abbrechen (rein: URL-Prüfung)
  appmode.rs   Installationsart installiert / portabel / lose exe (`decide` rein, getestet), Ort von uninstall.exe
  update.rs    Update-Check + -Download (Regel 24): Datei je Modus, digest → SHA-256, `.part`, nie überschreiben, ZoneId=3
  uninstall.rs Sys-Conf entfernen (Regel 23): Plan je Modus (rein), feste Orte, Links nie folgen, WebView2-Ordner beim Beenden
  -- Modul Netz (aus Net-Conf, inhaltlich unverändert) --
  adapters.rs runner.rs actions.rs dns.rs porttest.rs tables.rs wifi.rs wifiprofile.rs traffic.rs
  connections.rs icmp.rs monitor.rs lan.rs wol.rs ipprofile.rs
  -- Modul Infos (Etappe 1, nur lesen) --
  val.rs       Val<T> (ok / na + Grund / empty = Platzhalter / admin) + Platzhalter-Erkennung (getestet)
  smbios.rs    SMBIOS-Rohtabelle (GetSystemFirmwareTable 'RSMB') selbst parsen: Typ 0,1,2,3,4,16,17 (robust, getestet)
  sysinfo.rs   Reiter System: Gerät, Startmodus, Secure Boot, TPM (tbs.dll), Windows, Aktivierung (slc.dll), Benutzer, Region
  hwinfo.rs    Reiter Hardware: CPU (Registry + GetLogicalProcessorInformationEx), RAM, Grafik (SetupAPI), Bildschirme
  storage.rs   Reiter Laufwerke: IOCTL_STORAGE_QUERY_PROPERTY, Volumes; Gesundheit über ps.rs (Get-PhysicalDisk)
  battery.rs   Reiter Akku: IOCTL_BATTERY_QUERY_* + GetSystemPowerStatus
  software.rs  Reiter Software: Uninstall-Schlüssel, versteckte Einträge, Duplikate zusammenführen
  ps.rs        PowerShell als letzter Ausweg: nur feste Skripte (&'static str), -NoProfile -NonInteractive, Zeitlimit
  report.rs    Bericht speichern: GetSaveFileNameW, nur .html/.txt, atomar, zuletzt gespeicherten Bericht öffnen
  winutil.rs   UTF-16-Helfer, OwnedHandle, NoErrorDialogs (keine „Datenträger einlegen“-Dialoge)
  -- Modul Temps (Etappe 2, nur lesen) --
  temps.rs     Schwellen (zentrale Quelle), Messrunde `temps_read` mit Sitzung (Handles zwischen Runden), `temps_release`
  pdh.rs       CPU-Takt + ACPI-Zonen über PDH (englische Zählernamen), CPU-Zeiten (GetSystemTimes)
  gpu.rs       NVML (dynamisch, absoluter Pfad) + D3DKMT (wie Task-Manager) für Grafik
  smart.rs     Laufwerkstemperatur (StorageDeviceTemperatureProperty), NVMe-Log 02h, ATA-SMART – Parser rein + getestet
  pawnio.rs    PawnIO: Zustand, Download (WinHTTP), SHA-256 + Signatur, Installation/Deinstallation (UAC)
  cpu_temp.rs  CPU-Temperatur über PawnIO: feste Register-Whitelist, eingebettete Module, Formeln Intel/AMD
  sha256.rs    SHA-256 (FIPS 180-4) ohne Crate
  -- Modul Checks (Etappe 3, nur lesen) --
  checks/mod.rs       Finding/Status, feste Job-Liste (JOBS) mit Zeitlimit pro Job (eigener Thread), checks_jobs/checks_run
  checks/hardware.rs  Laufwerke (smart::worst_mark), Temperatur, freier Platz, Akku, RAM – Erfassen getrennt von Bewerten
  checks/windows.rs   Supporttabelle (WIN11_RELEASES, WIN10_*), letztes Update (CBS RollupFix), Neustart, Laufzeit,
                      Aktivierung, Geräte-Manager (SetupAPI/CfgMgr), Grafiktreiber, Abstürze (EvtQuery 41/6008/1001)
  checks/security.rs  Virenschutz/Firewall (WSC, COM), BitLocker (Shell-Eigenschaft, Admin-Rückfall CIM), Secure Boot, TPM
  checks/win11.rs     Windows-11-Bereitschaft: Kriterien + vorsichtige CPU-Zuordnung (getestet)
  checks/cooling.rs   Kühlungs-Check: Lastthreads, Watchdog, Abbruchbedingungen, Bewertung (rein, getestet)
  checks/open.rs      feste Liste der Öffnen-Ziele (ms-settings:, windowsdefender:, System32-Programme)
  checks/store.rs     letztes Ergebnis pro Gerät (Hash der MachineGuid) in config.json, strenge Prüfung
  checks/fmt.rs       de-CH-Zahlen/Daten für Backend-Texte
  checks/repair.rs    die drei Reparaturen (Regel 22): Temp-Regel/Orte, Firewall-Plan (nie aus), DISM/SFC feste Argumente
  -- Modul Leistung (Etappe 4, SCHREIBT – nur über die Whitelist) --
  perf/mod.rs         Typen (PerfValue inkl. Unset), Def/Store (Whitelist-Eintrag), build_state, read_all, Befehle
  perf/power.rs       Whitelist Energie: Plan, Energiemodus (dynamisch, Win 11), Zeitlimits, Schnellstart; GUIDs, TIMEOUTS
  perf/visual.rs      Whitelist Effekte (SPI-Konstanten, SpiStyle je Doku), Transparenz, Tabellen REDUCED/STANDARD
  perf/extras.rs      Whitelist Windows-Extras (nur Belegtes)
  perf/startup.rs     Autostart lesen (Run, Startordner), StartupApproved-Kodierung (rein, getestet), schalten
  perf/modes.rs       Modi (feste Zielwerte), Erkennung „Aktuell: …“ (rein, getestet)
  perf/plan.rs        Planer: Ist + Wunsch → Schritte (rein, getestet), Beschriftung für den Verlauf
  perf/snapshot.rs    perf-history.json: Format, Gerätebindung (MachineGuid + SID), atomar + zurücklesen, Abweichungen
  perf/store.rs       dünne Windows-Schicht: lesen/schreiben je Store, Richtlinien erkennen (nur lesen)
  perf/exec.rs        EINZIGER Schreibweg: Snapshot zuerst, Schritte mit Zurücklesen, Abbrechen, gespeicherter Plan
  -- Modul Einrichten (Etappe 5, SCHREIBT/ENTFERNT/INSTALLIERT – nur über feste Listen) --
  setup/mod.rs        Typen (StepKind, RowResult), Planer `plan_setup` (rein), Ablauf `run` (Hands-Trait, getestet), Befehle
  setup/settings.rs   Whitelist-Erweiterung (HKCU: Datenschutz, Explorer, Taskleiste) – hängt an perf::defs(), Wirkungs-Hinweise
  setup/appx.rs       feste Apps-Liste APPS (ID → Paketnamen), Negativliste NEVER, Auflösung, Fehlertexte, PackageManager
  setup/winget.rs     kuratierte Liste CURATED, ID-Regel, Argumentbau (ALLOWED_FLAGS/FORBIDDEN), Exit-Codes, Ausgabe, Prozess
  setup/updates.rs    Windows Update Agent: nur suchen (BeginSearch/RequestAbort), Einordnung (rein)
  setup/presets.rs    Preset-Format, strenger Parser, Dateinamen, eingebautes Beispiel, Ordner „Presets“
  setup/log.rs        Protokoll setup-log.json: gerätegebunden, max. 200, bereinigt
src-tauri/pawnio-modules/  IntelMSR.bin, AMDFamily17.bin (signiert, unverändert, LGPL-2.1) + COPYING + README
src/
  main.ts      Fenster-Gerüst: Chrome, Seitenleiste, Module, Verlauf (Zurück/Vorwärts), Tasten, Kompaktmodus
  modules.ts   Module: Reihenfolge, Icons, Etappen
  settings.ts  Einstellungen (localStorage), ModuleId/NetSection/ViewId, applySettings() → --fs
  design.ts    Schriftgrössen-Grenzen + WCAG-Kontrast (rein, getestet)
  styles.css   DAS Design-System (alle Variablen in :root) + Bausteine + Seiten
  api.ts       Brücke zu Tauri – fällt auf mock.ts zurück, wenn keine Tauri-API da ist
  state.ts     App-Zustand (Adapter, Admin, Hostname, WLAN, Windows-Version)
  nav.ts       Sprünge zwischen Ansichten ohne Import-Schleifen (nav.show(ViewId) – Modul oder Netz-Bereich)
  statusmsg.ts Regeln der Statusleiste (rein, getestet): Meldungen gehören zu ihrem Modul, verschwinden beim Wechsel
  overviewutil.ts Übersicht rein + getestet: Spalten/Anordnung, Zeilen „Letzte Checks“, Temperaturbalken, SMART-Status
  registry.ts  Befehls-Registry der Palette; fuzzy.ts Suche
  infotypes.ts Typen des Moduls Infos (wie die Rust-Structs); infostore.ts EIN Zwischenspeicher (lazy, bis F5)
  infoutil.ts  Infos-Logik rein + getestet: Val-Texte, Schwellen (USAGE_*, BATTERY_*), Labels, Software-Filter
  format.ts    rein + getestet: Werte-Umbruch (isShortValue/breakParts), de-CH-Formate (1'234.5, 02.12.2026, 14:30)
  report.ts    Bericht-Renderer HTML/Text (rein); reportsections.ts Abschnitte aus Daten; reportregistry.ts Anmeldung
  …            Logik aus Net-Conf: actions.ts, commands.ts, events.ts, health.ts, netutil.ts, ping.ts, pingscale.ts,
               tracert.ts, messages.ts, subnet.ts, ipprofile.ts, traffic.ts, wifiutil.ts, update.ts, validate.ts, config.ts
  ui/          widgets.ts (Bausteine), icons.ts (eigene SVGs), chrome.ts (Titelleiste + Toolbar), dom.ts, statusbar.ts,
               console.ts, modal.ts (Sheet), palette.ts, latencygraph.ts, admin.ts, updates.ts
  views/       overview.ts (Dashboard), placeholder.ts, settings.ts, gallery.ts (?gallery=1), compact.ts,
               net.ts (Modul Netz: Segmented Control + Bereiche) und net/ (adapters, actions, tests/, tables, lan,
               wifi, traffic/, tools/ – die Seiten von Net-Conf), infos.ts (Modul Infos) und infos/ (common, system,
               hardware, drives, battery, software)
  ui/reportdialog.ts  Sheet „Bericht exportieren“ (Abschnitte, Format, Zwischenablage, Speichern)
  temptypes.ts / tempsutil.ts (rein + getestet: Schwellen-Spiegel, Takte, Verlauf, SMART-/PawnIO-Texte) / tempstore.ts
  (Verlauf + Min/Max, Einmal-Messung) / tempsreport.ts (Abschnitt „Temperaturen“, SMART-Tabellen)
  views/temps.ts (Modul Temps) + views/temps/sensor.ts · views/pawnio.ts (Karte, Installations-Sheet, Deinstallieren) ·
  views/infos/smart.ts (SMART-Details) · mock-temps.ts, mock-pawnio.ts
  checktypes.ts / checksutil.ts (rein + getestet: Zählen, Sortieren, Öffnen-Texte, Berichtsabschnitt „Prüfungen“) /
  checkstore.ts (Läufer: PARALLEL_JOBS, Fortschritt, Abbrechen, letztes Ergebnis) · views/checks.ts (Modul Checks) +
  views/checks/finding.ts (Befund-Zeile) + views/checks/cooling.ts (Kühlungs-Check) · mock-checks.ts
  perftypes.ts / perfutil.ts (rein + getestet: Zeilen, Vormerken, Texte, Bericht „Leistung & Einstellungen“) /
  perfstore.ts (Zustand + Vormerkung) · views/power.ts (Modul Leistung) + views/power/parts.ts (Zeile, Modus, Leiste,
  Abweichung) + views/power/startup.ts (Autostart-Tabelle) + views/power/sheet.ts (Vorschau, Anwenden, Ergebnis, Verlauf)
  + views/power/gallery.ts · mock-perf.ts
  setuptypes.ts / setuputil.ts (rein + getestet: Vormerken, Preset übernehmen, Sperren, Texte, Updates, Bericht „Einrichtung“) /
  setupstore.ts (Zustand + Vormerkung) · views/setup.ts (Modul Einrichten) + views/setup/parts.ts (App-/Programm-Zeile,
  Ergebnis) + views/setup/sheet.ts (drei Gruppen, Häkchen, Ablauf) + views/setup/updates.ts + views/setup/presets.ts
  (Preset-Leiste, Speichern, Protokoll) + views/setup/gallery.ts · mock-setup.ts
  Etappe 7: compactutil.ts (rein + getestet: Ansicht je Modul, wer misst, Grössen, Temperaturzeilen) + views/compact/temps.ts ·
  update.ts + ui/updates.ts (Karte UPDATES in den Einstellungen) · uninstallutil.ts (rein) + views/uninstall.ts (Karte
  „SYS-CONF ENTFERNEN“, Sheet) + mock-uninstall.ts · repairutil.ts (rein) + views/checks/repair.ts (Sheets, Karte
  „Reparaturen“) + mock-repair.ts
docs/design/uebersicht-mockup.html   freigegebene Design-Vorlage (massgebend)
docs/design/screenshots/<version>/   Screenshots der Mock-Oberfläche (v0.6.0 vorher, v0.7.0 nachher)
assets/logo.svg                      Logo-Quelle (Platzhalter), Icons daraus erzeugen
```
Neue Module bekommen eigene Ordner unter `views/<modul>/` und – falls Backend nötig – eigene `.rs`-Dateien.

## Design-Regeln (Mac OS X 10.4–10.6, „Tiger bis Snow Leopard“)
- **Massgebend ist `docs/design/uebersicht-mockup.html`** für das Aussehen (Farben, Schriftgrössen, Abstände, Balken, Knöpfe,
  Aufbau der Karten). Eng daran halten. Die Vorlage ist für 1180×760 gezeichnet – für grosse Fenster gilt das Raster unten.
- **Seitenraster (Etappe 6, für alle Module):**
  - EIN Inhaltscontainer pro Seite (`.view`), horizontal zentriert: Übersicht, Infos, Netz höchstens **1440 px**
    (`--page-max`), Listen und Formulare (Temps, Checks, Leistung, Einrichten, Einstellungen) höchstens **1100 px**
    (`.page-narrow`, `--page-max-narrow`). Alle Blöcke einer Seite haben dieselbe linke und rechte Kante.
  - Innenabstand 16 px oben/unten, 20 px links/rechts, **14 px zwischen Blöcken** (`.view` gap), 12 px zwischen Karten.
  - **Ein Seitenkopf** für alle Module: `pageHead()` (Icon-Kachel 46 px, Titel 17 px fett, eine Unterzeile 11 px grau,
    Aktionen rechts). **Reiter** (`tabs()`) immer unter Kopf/Preset-Leiste, zentriert über dem Inhalt, nie angeklebt.
  - Übersicht: ab **1120 px** Inhaltsbreite vier Spalten in zwei Zeilen, darunter drei Spalten mit flacher Leistungskarte
    (`overviewutil.ts`, getestet). Karten werden nicht auf die Fensterhöhe gestreckt: Zeilen 200–260 px, Rest bleibt frei.
    Kartentitel = Link ins Modul, keine „Details →“-Links in den Köpfen. Werte einzeilig mit `kvLine()` (kürzt mit „…“).
  - Seiten mit Vorgemerkt-Leiste (Leistung, Einrichten): `.view-fill` + `.fill-body` – nur der Inhalt scrollt, die Leiste
    bleibt sichtbar und verdeckt nie eine Zeile.
  - Lange Werte (Seriennummern, Modelle, Pfade) in Tabellen und Karten mit `clipValue()`/`valView(…, { clip: true })`:
    nie umbrechen, nie Nachbarn überdecken, voller Wert im Tooltip, Klick kopiert. Wichtige Spalten bekommen Mindestbreiten.
  - Listenzeilen (Einrichten) mit `listRow()`: die ganze Zeile schaltet das Häkchen, ab 900 px Containerbreite zwei Spalten.
  - Alle Layoutwerte stehen als Variablen in `:root` (Gruppe „Seitenraster“) – nicht in den Modulen einzeln.
  - **`.view` ist nur der Seitencontainer, nie verschachtelt** (v0.7.1). `.view` hat `margin: 0 auto` und
    `container: page / inline-size` – verschachtelt wird der innere Container in der Flex-Spalte 0 px breit.
    Bereiche innerhalb einer Seite (z. B. Netz → Tests) bekommen `.view-group` (Flex-Spalte, `--gap-block`,
    leere Kinder ausgeblendet). Die Markierung `subview` hat bewusst kein CSS – nicht global gestalten.
    Test: `layout.test.ts`.
- **Screenshot-Prüfung bei jeder sichtbaren Änderung (verbindlich):** Mock-Oberfläche in 1100×680, 1366×728 und
  1646×981 rendern (vorher und nachher). **Die Prüfung umfasst jeden Reiter und Unter-Reiter, nicht nur die
  Startansicht** (Vorwahl über `localStorage`, z. B. `sysconf.netSection`, `sysconf.testsTab`), und nach Möglichkeit
  den Zustand mit Ergebnissen, nicht nur den Leerzustand. Mit der Vorlage vergleichen, prüfen auf Abschneiden, Überlappen, falsche
  Umbrüche, ungleiche Kanten, unbeabsichtigte Scrollbalken, verwaiste Karten; zusätzlich messbar per Skript
  (`scrollHeight <= clientHeight`, gleiche Kanten, kein `scrollWidth > clientWidth` ohne gewollte „…“,
  `document.querySelectorAll('.view .view').length === 0`, jeder sichtbare Bereich so breit wie der Seitencontainer). Nachher-Bilder
  (nur Mock-Daten) unter `docs/design/screenshots/<version>/`. Lässt sich kein Browser starten: zuoberst im PR sagen.
- **Neue Karten oder Seitenelemente nur mit Begründung im PR.** Statusmeldungen gehören zu ihrem Modul (`statusmsg.ts`).
- **Ein zentrales Design-System in `src/styles.css`:** Alle Farben, Verläufe, Schatten, Radien, Abstände und
  Schriften sind Variablen in `:root`. **Ausserhalb von `:root` keine Farbwerte** (Test prüft das).
  Grössen in rem als `calc(<px bei 12 px>rem / 12)` – so skaliert alles mit Strg +/−/0 (`--fs`, 10–18, Standard 12).
- Bausteine **immer** aus `src/ui/widgets.ts` verwenden (Galerie: `?gallery=1`):
  `panel()/card()` Karte · `tbutton()` Button (`primary` = Aqua-Standard-Button, eine Hauptaktion pro Bereich,
  `small`) · `texButton()` Toolbar-Button · `tabs()` Reiter und `choice()` Auswahl als Segmented Control ·
  `checkbox()` · `radio()` · Felder `.tinput`, `.tselect` in `.select-wrap`, `searchField()` · `progress()` ·
  `valView()` Wert mit Zustand (dazu `unavailable()` „nicht verfügbar“, `notSetBadge()` „nicht hinterlegt“,
  `needsAdmin()` „nur mit Adminrechten“ + Neustart) · `badge(…, "warn")` gelbes Badge ·
  `copyable(wert, text, { breakable })` (kurze Werte brechen nie um; `breakable` für Versionen in Tabellen) ·
  `statusDot()/statusText()` (grün/gelb/rot/grau) · `badge()`, `adminBadge()`, `dangerBadge()` („!“),
  `win11Badge()` + `winOnly11(el, isWin11)` · `table()` (abwechselnd gefärbte Zeilen, sortierbar) · `kvRow()` ·
  `copyable()` · `pageHead()` · `confirmDialog()` (Sheet) · `status()` (Statusleiste statt Toasts).
  Etappe 6: `panel(…, { link })` Kartentitel als Link · `kvLine()` Wertzeile (einzeilig, „…“, Tooltip) · `clipValue()`
  langer Wert gekürzt + Kopieren · `listRow()` Listenzeile (ganze Zeile schaltet) · `wholeRowToggles()`.
  `tag("[TEXT]", kind)` aus Net-Conf bleibt: wird zu Punkt + Wort bzw. Badge.
- **Fenster:** eigene Titelleiste (`decorations: false`, `shadow: true`), Titel mittig, Ziehbereich
  `data-tauri-drag-region="deep"` (Doppelklick maximiert, Aero Snap). **Fensterknöpfe rechts** in der
  Windows-Reihenfolge (Minimieren, Maximieren/Wiederherstellen, Schliessen) im Aqua-Gel-Look.
- Aufbau: Titelleiste + Toolbar als ein grauer Verlauf → Seitenleiste (GERÄT / WERKZEUGE, Einstellungen unten,
  **farbige Icons**) → Inhalt → Statusleiste (Admin-Status, Meldungen, Version). Unter-Reiter = Segmented Control.
- Schrift `"Lucida Grande", "Lucida Sans Unicode", "Segoe UI", sans-serif`, 12 px; Konsole/Befehle `--font-mono`.
- **Icons:** eigene, einfache Strich-SVGs in `ui/icons.ts` (Farbe über Klasse `ic-*`). **Keine Emojis**, keine
  Apple-Grafiken, kein Icon-Font aus dem Netz.
- Rücksicht auf schwache Hardware: Verläufe/Schatten nur per CSS, **keine Blur-Effekte**, **keine Animationen**
  ausser kurzen Übergängen (`--t-fast`).
- Kein dunkler Modus (vorerst). Kontrast: Text ≥ 4.5:1, gedimmt ≥ 3:1 (Test).

## Sicherheitsprinzipien (für alle Module, die etwas am System ändern)
- **Feste Whitelist statt freier Befehle:** Das Frontend schickt nur IDs/Objekte (z. B. Aktions-ID, `NetCommand`,
  Profilname), Programme (`%SystemRoot%\System32\…`) und Argumente baut nur das Backend. Keine Shell dazwischen.
- Freie Eingaben im Backend streng validieren (Frontend-Prüfung ist nur Komfort). Ziele nie mit `-` beginnen,
  Adapternamen nur exakt aus der aktuellen Liste.
- **Vorschau alt → neu** vor jeder Änderung, `confirmDialog({ danger: true })` bei allem, was unterbricht/ändert.
- **Snapshot und Rückgängig:** vorher sichern, nachher bestätigen lassen, sonst automatisch zurück (Vorbild: IP-Profile).
- **Admin-Kennzeichnung:** Funktionen mit Adminrechten tragen das Admin-Badge; ohne Rechte gedimmt + Neustart-Angebot.
- **Nie ungefragt etwas herunterladen oder installieren.** Externe Dienste nur auf Klick (ipify).
  Einzige Ausnahme: Update-Check beim Start (`api.github.com`, nur `releases/latest` des eigenen Repos, max. 1×/24 h,
  abschaltbar; im Backend, `update.rs`). Neue Hosts für das WebView müssen in die CSP (`connect-src` in `tauri.conf.json`),
  Hosts für das Backend in die Allowlist des jeweiligen Moduls (`update.rs`, `pawnio.rs`).
- **BitLocker-Wiederherstellungsschlüssel werden nie gelesen oder angezeigt** (auch nicht teilweise, auch nicht im Bericht).
  Gelesen wird nur der Schutzstatus des Systemlaufwerks.
- **Heruntergeladene Dateien vor dem Ausführen per Signatur prüfen** (Authenticode/WinVerifyTrust, erwarteter Herausgeber) –
  gilt z. B. für PawnIO (Etappe 2: zusätzlich fester SHA-256) und winget-Pakete (Etappe 5).
- **Hardware-Register nur über eine feste Whitelist lesen:** Es gibt keine allgemeine „lies beliebiges Register“-Funktion,
  die das Frontend aufrufen kann, und nie eine Schreiboperation. Adresse und Modul-Funktion stehen fest im Backend
  (`cpu_temp::Register`, privat); ein neuer Eintrag braucht einen Grund im PR und einen Test.
- **Regel 21 (Etappe 6):** Webseiten und Store-Seiten werden nur aus einer festen Liste geöffnet (`links.rs`). Das Frontend
  schickt nur eine ID, die Adresse steht im Backend. Nie aus Presets oder Eingaben. **Sys-Conf öffnet keinen Browser mit
  Adminrechten:** erhöht über die Desktop-Shell (`links::open_web`, Weg nach Raymond Chen), klappt das nicht → nichts öffnen,
  Adresse mit „Kopieren“ zeigen. Gilt auch für Release-Seite, PawnIO-Info und App-Installer-Link.
- URLs/Ordner öffnet nur das Backend (`open_release_page` nur `https://github.com/<owner>/<repo>/releases…`,
  `open_data_folder` nur den eigenen Datenordner). Owner/Repo: `REPO_OWNER/REPO_NAME` in `desktop.rs` und `update.ts`
  (`fralineel-kiesel/sys-conf`).
- Prozesse mit `CREATE_NO_WINDOW`, Ausgabe mit OEM-Codepage dekodieren. Windows-Code mit `#[cfg(windows)]` kapseln.
- C-Arrays variabler Länge über `addr_of!` lesen; Speicher immer freigeben (Drop-Guards). Konservativ coden.

## Modul Infos und Bericht (Etappe 1)
- **Nur lesen.** Nichts ändern, nichts in die Registry schreiben, nichts installieren.
- **Datenquellen:** zuerst windows-sys/Registry, PowerShell nur als letzter Ausweg (`ps.rs`: feste Skripte,
  Zeitlimit, nur beim Öffnen des Reiters, nie beim Start/Hintergrund). Zurzeit nur für die Laufwerks-Gesundheit.
- **Lazy:** Reiter laden beim ersten Öffnen über `infostore.ts`, bleiben bis F5; Ladehinweis erst nach 300 ms.
- **Einzelne Fehler:** jeder Wert ist ein `Val<T>` – „nicht verfügbar“ (Grund im Tooltip), nie eine Fehlerseite.
- **Platzhalter der Hersteller** („To Be Filled By O.E.M.“, „Default string“, „System Serial Number“, „Not
  Specified“, „None“, „N/A“, „0123456789“, nur Nullen/nur F …) erkennt `val::is_placeholder` (Rust, getestet) →
  Anzeige „nicht hinterlegt“ mit Tooltip „Der Hersteller hat hier nichts eingetragen“. Neue Fälle dort ergänzen.
- **Netzlaufwerke nie abfragen** (kein GetVolumeInformation/GetDiskFreeSpace auf DRIVE_REMOTE – ein getrenntes
  Netzlaufwerk blockiert minutenlang). Nur Buchstabe und Pfad aus HKCU\Network. Optische Laufwerke ebenso nicht.
- **Schwellen** als Konstanten in `infoutil.ts` (`USAGE_WARN` 0.9, `USAGE_CRIT` 0.95, `BATTERY_GOOD` 80,
  `BATTERY_WORN` 60) – spätere Checks nutzen dieselben.
- Produktschlüssel nie lesen (nur `PartialProductKey` = letzte 5 Zeichen, nur in der Ansicht, nicht im Bericht).
- **Berichtsabschnitte (Regel für alle Etappen):** Jedes Modul liefert seine Daten als `ReportSection
  { id, title, rows, tables, notes }` und meldet sie mit `registerReportSection({ id, title, order, defaultOn,
  available?, build })` in `src/reportregistry.ts` an. EIN Exporter (`report.ts`, reine Funktionen) rendert HTML
  oder Text – **den Exporter für neue Abschnitte nicht ändern**. Leere Werte → „nicht verfügbar“, alles escaped,
  HTML ohne externe Ressourcen/JS. Nie in einen Bericht: öffentliche IP, WLAN-Passwörter/-Schlüssel, Produktschlüssel.

## Modul Temps und PawnIO (Etappe 2)
- **Nur lesen.** Keine Lüfter-/Takt-/Spannungsänderung, keine Aufzeichnung auf die Platte, keine Hintergrund-Alarme.
- **Messen nur bei sichtbarer Seite:** Modulwechsel, Kompaktmodus, Fenster minimiert/verdeckt (`visibilitychange`) oder
  „Pause“ → keine Messung, Handles frei (`temps_release`). Ein Backend-Befehl pro Runde, kein Dauer-Thread.
  Takte als Konstanten in `tempsutil.ts`: CPU + GPU 1 s, Weitere Sensoren 2 s, Laufwerke 5 s, Verlauf 60 s.
  Übersicht und Bericht machen eine **Einzelmessung** (`keep: false`).
- **Schwellen – zentrale Quelle `temps.rs`** (CPU/GPU 80/90, SSD 65/75, HDD 45/55 °C), gespiegelt in `tempsutil.ts`
  (Test vergleicht beide). Meldet ein Laufwerk plausible eigene Grenzwerte, gelten diese. Etappe 3 nutzt dieselben.
- **PDH immer mit `PdhAddEnglishCounterW`** (englische Zählernamen) – deutsche Namen sind sprachabhängig.
  ACPI-Zonen über PDH (nicht WMI), Anzeige „ACPI-Zone `_TZ.TZ00`“ mit Hinweis, ohne Bewertung.
- Mainboard-Lüfter stellt Windows nicht bereit – nicht versuchen (kein SuperIO, kein EC).
- **PawnIO – verbindliche Regeln:**
  1. Nichts wird je ohne ausdrücklichen Klick des Benutzers heruntergeladen oder installiert.
  2. Sys-Conf bündelt keinen Treiber und keinen Installer in der exe und lädt den Treiber nicht selbst in den Kernel.
  3. Nie die Variante `-unrestricted` (die testsignierte) verwenden.
  4. Es gibt keine allgemeine „lies beliebiges Register“-Funktion, die das Frontend aufrufen kann, und nie eine Schreiboperation.
  5. Der Installations-Dialog sagt: „Auf Firmen-PCs vorher mit der IT abklären“.
- Installer fest gepinnt in `pawnio.rs` (Version, URL, SHA-256, Herausgeber-CN `namazso.eu`). Download nur https, nur
  `ALLOWED_HOSTS`, Weiterleitungen selbst prüfen, max. 20 MB. Prüfung SHA-256 **und** WinVerifyTrust vor dem Start,
  Datei während Prüfung und Installation gesperrt, danach gelöscht. Offline-Datei neben der exe: nur derselbe Hash.
  Frontend schickt nur `local: bool` – nie URL oder Pfad. Deinstallieren nur, wenn `pawnio_installed_by_sysconf`
  (config.json, setzt nur das Backend) und der Deinstaller gültig signiert ist.
- Neue PawnIO-Version: Version, URL, SHA-256 in `pawnio.rs` nachführen (Quelle: offizielles Release / winget-Manifest),
  Signatur prüfen. Neue Module: unverändert aus dem offiziellen Release, Prüfsumme in Test + README.

## Modul Checks und Kühlungs-Check (Etappe 3)
- **Die Prüfung ist rein lesend.** Nichts reparieren, keine Einstellung ändern, nichts installieren, kein Netzwerkzugriff,
  Netzlaufwerke nie anfassen. Kein chkdsk, kein RAM-Test, kein Benchmark, keine GPU-Last, keine geplanten Checks.
  Ändern dürfen nur die drei Reparaturen aus Etappe 7 (Regel 22), jede auf eigenen Klick mit Bestätigung.
- **Nur auf Klick** („Prüfung starten“, F5 im Modul, Palette) – nie automatisch, nie beim Start, nie im Hintergrund.
  Ein gestarteter Lauf darf zu Ende laufen, wenn man das Modul wechselt (max. ~30 s); „Abbrechen“ startet keine weiteren Jobs.
- **Jede Prüfung ist ein Job** in `checks::JOBS` (eigener Thread, eigenes Zeitlimit). Fehler, Panik oder Zeitüberschreitung →
  nur diese Zeile „nicht prüfbar“ mit Grund. Daten erfassen und bewerten getrennt; Bewertung = reine, getestete Funktion.
  „Nicht prüfbar“ zählt nie als „in Ordnung“; was nicht zutrifft (z. B. kein Akku), liefert keine Zeile.
- PowerShell nur als letzter Ausweg (`ps.rs`, feste Skripte): zurzeit nur der BitLocker-Rückfall mit Adminrechten.
- **Öffnen-Ziele nur über die feste Liste** `checks/open.rs` (`TARGETS`). Das Frontend schickt nur die ID; Texte in
  `checksutil.ts` (`OPEN_LABEL`, Test vergleicht). Neue Ziele: Grund im PR, unter Win 10 und 11 prüfen.
- **Schwellen** als benannte Konstanten oben in `checks/hardware.rs`, `windows.rs`, `win11.rs`, `cooling.rs`; Werte aus
  Etappe 1/2 werden wiederverwendet (Akku/RAM = `infoutil.ts`, Temperaturen = `temps.rs`, SMART = `smart::worst_mark`, eine Quelle
  für Infos und Checks). Spätere Etappen nutzen dieselben.
- **Supporttabelle der Windows-Versionen** steht in `checks/windows.rs` (`WIN11_RELEASES`, `WIN10_*`, `TABLE_AS_OF`) und
  **muss nachgeführt werden** (neue Releases, Enddaten). **Massgebend ist die Release-Health-Tabelle** „Windows 11 release
  information“ (Lifecycle-Seiten nennen dieselben Daten teils einen Tag später). Nur Versionen, die dort stehen; „End of
  updates“ ohne Datum = `End::Ended`. Enterprise/Education/Enterprise multi-session nie mit dem Home/Pro-Datum prüfen.
  LTSC und unbekannte/neuere Builds gelten nie als abgelaufen → „nicht prüfbar“.
- **Letztes Ergebnis gebunden an das Gerät:** `checks/store.rs`, Schlüssel = gekürzter SHA-256 der MachineGuid (nie die Guid,
  nie Seriennummern), höchstens 8 Geräte in config.json (`checksLast`, setzt nur das Backend). Nie das Ergebnis eines anderen PCs zeigen.
- Bericht „Prüfungen“ (`checksSection`, order 45) nimmt nur das gespeicherte Ergebnis – der Export startet nie eine Prüfung
  oder den Kühlungs-Check.
- **Kühlungs-Check – verbindliche Sicherheitsregeln:**
  1. Nur auf ausdrücklichen Klick + Bestätigungsdialog, nie Teil von „Prüfung starten“, nie automatisch. Nur eine Instanz.
  2. Last: ein Thread pro logischem Prozessor mit niedriger Priorität (`THREAD_PRIORITY_BELOW_NORMAL`), kein Crate.
     Jeder Thread kennt seine eigene Endzeit und ein Stopp-Flag. Keine GPU-Last.
  3. Watchdog: 5 s keine Abfrage (`cooling_poll`) → Stopp. Die Seite fragt jede Sekunde ab.
  4. Sofort stoppen bei: Abbrechen, Modulwechsel, Kompaktmodus, Fenster minimiert/verdeckt, Beenden (`RunEvent::Exit`),
     3 Lesefehlern, Grenze 10 s lang erreicht (Intel TjMax − 2 °C, AMD 98 °C), Energiesparen/Ruhezustand.
  5. Nur fest eingetragene Register (keine neuen auf der Whitelist): Intel-Drosselung = Bit 0 von IA32_PACKAGE_THERM_STATUS (ohne Package-Sensor IA32_THERM_STATUS),
     das Log-Bit wird ignoriert. Nie schreiben.
  6. Vom Benutzer abgebrochene Läufe werden nicht bewertet und nicht gespeichert.

## Modul Leistung (Etappe 4) – das erste Modul, das etwas verändert
### Sicherheitsregeln fürs Schreiben (verbindlich, für alle Module, die etwas ändern)
1. **Nichts ohne Klick.** Kein Anwenden beim Start, beim Beenden, beim Öffnen einer Seite oder aus dem Hintergrund. Kein Timer, kein Dienst, kein „Wächter“, der Einstellungen zurückschreibt.
2. **Whitelist im Backend.** Jede veränderbare Einstellung ist ein fester Eintrag (ID → Schlüssel/API, Wertart, erlaubte Werte, Adminpflicht, Windows-Versionen). Das Frontend schickt **nur IDs und erlaubte Werte**. Es gibt **keinen** Befehl „schreibe beliebigen Registrywert“, keinen Pfad, keinen Befehlstext vom Frontend.
3. **Erlaubte Orte:** HKCU (Einstellungen des Benutzers, StartupApproved), die `powrprof`-API, `SystemParametersInfoW` und genau **zwei** HKLM-Ziele: Schnellstart und HKLM-StartupApproved, beide nur mit Adminrechten. Sonst nichts. Keine Dienste, keine Prozesse beenden, keine Dateien löschen, keine Geplanten Aufgaben, kein Zugriff auf `HKLM\SOFTWARE\Policies`, ausser lesend zur Erkennung von Richtlinien.
4. **Snapshot zuerst, immer** (Ziel 7). Kann er nicht geschrieben werden, wird nicht geändert.
5. **Zurücklesen nach jedem Schreiben.** Stimmt der Wert nicht, gilt die Einstellung als „nicht angewendet“ mit Grund (z. B. Richtlinie oder Windows-Schutz), nicht als Erfolg.
6. **Richtlinien haben Vorrang:** Erkennbar durch Richtlinie gesetzte Einstellungen sind gesperrt, Sys-Conf versucht nicht, sie zu umgehen.
7. **Kein PowerShell, kein `powercfg.exe`, kein `reg.exe` zum Schreiben.** Nur native APIs. Muss ausnahmsweise etwas anderes her, lass die Einstellung weg und nenne sie im PR.
8. **Kein Neustart von `explorer.exe`, keine erzwungene Abmeldung, kein Neustart.** Wirkt etwas erst später, sagt das Sheet es.
9. **Jede Schreiboperation ist abbrechbar zwischen zwei Einstellungen** und die App darf dabei jederzeit beendet werden: Weil der Snapshot schon liegt, ist der Zustand immer wiederherstellbar. Das ist ein Testpunkt für mich.
10. **Adminpflicht ist pro Einstellung** (Metadatum der Whitelist). Ohne Adminrechte wird übersprungen und erklärt, nie abgestürzt.
11. **Berichte ändern nie etwas.** Der Bericht-Export liest nur.

### Umsetzung
- **Die Whitelist ist die einzige Schreibstelle:** `power::DEFS`, `visual::DEFS`, `extras::DEFS` (feste Einträge) und
  Autostart-Einträge aus der aktuellen Liste (`startup.rs`, nur StartupApproved). Geschrieben wird ausschliesslich über
  `perf/exec.rs` (Plan-ID vom Frontend → gespeicherter Plan → Snapshot → Schritte). Test `nur_erlaubte_orte` prüft Regel 3.
- **Ein Schreibweg für alles:** Modi und Einzelschalter merken im Frontend nur vor (`perfstore.ts`). [Anwenden …] → `perf_plan`
  (reine Funktion `plan::plan_steps`) → Sheet zeigt genau diese Schritte → `perf_apply(planId)` führt genau sie aus.
  Vor jedem Schritt: abgebrochen? Wert seit der Vorschau verändert? Danach zurücklesen. Rückgängig/Verlauf = derselbe Weg
  (`restore: <snapshotId>`), ein Wiederherstellen legt selbst wieder einen Snapshot an.
- **Snapshots:** `perf-history.json` im Datenordner (portabel `Sys-Conf-Daten`, sonst `%APPDATA%\Sys-Conf`), versioniert
  (`format`), atomar + zurückgelesen; kaputt → `.bak` + leerer Verlauf, zu neu → nie überschreiben (dann kein Anwenden).
  Gesichert werden **alle** verwalteten Einstellungen inkl. „nicht gesetzt“ (`Unset` → Rückgängig löscht wieder).
  Gebunden an Gerät **und** Windows-Benutzer (gekürzter SHA-256 aus MachineGuid + SID, nie Klartext), höchstens 10 pro
  Gerät/Benutzer. Fremde Snapshots (USB-Stick) werden ausgeblendet, nur ihre Anzahl genannt, nie wiederherstellbar.
- **`VisualFXSetting` ist nur zur Anzeige** (Raymond Chen, oldnewthing 20140123-00): umschreiben bewirkt nichts. Effekte nur über
  `SystemParametersInfoW` (Werteübergabe je Konstante laut Doku: `SpiStyle`), `SPIF_UPDATEINIFILE` + eigenes
  `WM_SETTINGCHANGE` mit `SendMessageTimeoutW(SMTO_ABORTIFHUNG)`. `UserPreferencesMask` nie von Hand. ClearType nur anzeigen.
- **Modi** (`modes.rs`): feste Zielwerte nur für Energiemodus + Effekte + Transparenz; Erkennung „Aktuell“ nur, wenn alle
  vergleichbaren Zielwerte passen und genau ein Modus passt. Ohne Energiemodus (Win 10) → vorhandener Plan als Rückfall.
- **StartupApproved:** 12 Bytes, erstes DWORD 2/6 = an, 3/7 = aus (Bit 0), danach FILETIME; anderes Format = „unklar“, nie anfassen.
  Beim Schalten ändern sich nur Statusbit und Zeitstempel. Geschützt: `SecurityHealth` (HKLM) und der eigene Eintrag „Sys-Conf“.
- **Nur Belegtes einbauen:** Was sich nicht aus Microsoft-Doku oder mehreren starken Quellen belegen lässt, kommt nicht in die
  Whitelist (Liste „weggelassen“ in den Modul-Kommentaren und im PR).
- Öffnen-Ziele `appsfeatures`/`backgroundapps` (Hintergrund-Apps) und `taskmgr` aus `checks/open.rs`.

## Modul Einrichten (Etappe 5) – entfernt Apps und installiert Programme
Riskanter als Leistung: Apps entfernen und Programme installieren kann kein Snapshot zurückdrehen. Die 11 Regeln aus
Etappe 4 gelten weiter (wörtlich), dazu:

### Sicherheitsregeln 12 bis 20 (verbindlich)
12. Apps entfernen nur aus der festen Liste (ID → Paketname im Backend). Die Negativliste (Ziel 2) wird immer geprüft, auch bei gültiger ID. Das Frontend schickt nie einen Paketnamen.
13. Kein Entfernen von Frameworks, Systempaketen, dem Store oder dem App Installer. (Der App Installer enthält winget; ohne ihn bricht der Bereich „Programme“.)
14. winget nur mit festem Pfad, festem Argument-Array, ohne Shell. Erlaubte Bausteine und Verbote wie in Ziel 4. Quelle immer `winget`, immer `--exact`.
15. Lizenzzustimmung nur mit dem Häkchen im Sheet. Ohne Häkchen kein `--accept-…`.
16. Presets sind Daten. Kein Befehl, kein Pfad, keine URL, keine freie Zeichenkette erreicht je `CreateProcess`, die Registry oder das Dateisystem ausser über eine Whitelist-ID oder die ID-Regel für winget. Unbekanntes wird übersprungen.
17. Nicht rückgängig zu machende Schritte (Apps entfernen, Programme installieren) sind im Sheet gekennzeichnet und bestätigungspflichtig (Häkchen je Gruppe).
18. Kein Eingriff in Richtlinien, Sicherheitsfunktionen und Windows Update: nichts unter `HKLM\SOFTWARE\Policies`, nichts an Defender, Firewall, UAC, SmartScreen, Windows-Update-Einstellungen.
19. Netzwerkzugriff durch Sys-Conf nur an bereits dokumentierten Stellen – Modul Netz, öffentliche IP, PawnIO, Update (Regel 24) – und nie ohne Anlass durch den Benutzer. Der bestehende Update-Check beim Start (abschaltbar) bleibt. Im Modul Einrichten geht Netzwerk nur über winget und die Windows Update Agent API, beides nur auf Klick. *(Angepasst in Etappe 7.)*
20. Kein erzwungener Neustart und keine Abmeldung, auch nicht nach `0x8A150109`. Das Ergebnis sagt „Neustart nötig“.

**Erweiterung von Regel 3 (erlaubte Orte), genau diese Orte:** `PackageManager` (nur Entfernen aus der Liste), `winget.exe`
(Regel 14), Windows Update Agent (nur Suchen) und neue HKCU-Whitelist-Einträge (`setup/settings.rs`). Regel 7 bleibt:
**`winget.exe` ist die einzige Ausnahme für ein externes Programm** – Begründung: Für das Installieren gibt es keine native,
dokumentierte API, die ohne weitere Abhängigkeiten auskommt (die winget-COM-API bräuchte ein eigenes Paket und Registrierung).

### Belegstufen (verbindlich für jeden Whitelist-, Apps- und Programm-Eintrag)
- **A** – von Microsoft dokumentiert (Learn, Policy CSP, Win32-/WinRT-Referenz): darf rein.
- **B** – undokumentiert, aber von mindestens zwei unabhängigen, etablierten Quellen gleich beschrieben und per Zurücklesen
  prüfbar: darf rein, Vermerk „undokumentiert“.
- **C** – nur Forenwissen, eine einzige Quelle oder widersprüchlich: kommt **nicht** rein (Liste „weggelassen“ im PR).
- Tabelle aller Einträge mit Ort, Stufe und Quelle: `docs/einrichten-quellen.md` (Test prüft, dass jede ID dort steht).
  Neue Einträge: zuerst dort belegen, dann einbauen.

### Umsetzung
- **Ein Ablauf:** Vormerken (Frontend, `setupstore.ts`) → `setup_plan` (rein: `plan_setup`; Einstellungen über
  `perf::plan::plan_steps`) → Sheet mit drei Gruppen und Kopfsätzen → `setup_apply(planId, ack)` → `setup::run`:
  Snapshot (wie Etappe 4) → Gruppe 1 über `perf::exec::execute` → Gruppe 2 → Gruppe 3. Gelingt der Snapshot nicht: Gruppe 1
  wird nicht geändert, 2 und 3 laufen, wenn bestätigt. Abbrechen zwischen zwei Schritten, nie mitten in einer (De-)Installation.
  Nur ein Schreibvorgang gleichzeitig (dasselbe Schloss wie Leistung: `perf::exec::APPLYING`).
- **Einstellungen** sind Einträge derselben Whitelist (Gruppen `privacy`/`shell`, nur HKCU, nie Admin, nie Policies); dieselbe
  Rückgängig-Logik und derselbe Verlauf wie Leistung. `Kind::Choice` + `Store::RegChoice` = DWORD mit festen Werten
  (`offered` schreibbar, `known` nur Anzeige/Wiederherstellen). Keine Änderungsmeldung (nicht dokumentiert) – das Sheet sagt
  „wirkt im nächsten Explorer-Fenster“ bzw. „nach erneuter Anmeldung“.
- **Apps:** `appx::APPS` (Paketnamen = `Package.Id.Name`), `appx::NEVER_EXACT`/`NEVER_PREFIX` + `IsFramework` + `SignatureKind=System`.
  Auflösung und Negativliste noch einmal direkt vor `RemovePackageAsync`. „Für alle Konten“ = `RemoveForAllUsers`
  (ab Win 10 2004) + `DeprovisionPackageForAllUsersAsync` (Adminpflicht laut Doku). Fehlercodes → Sätze (`removal_error`).
- **Programme:** `winget::CURATED` (IDs in microsoft/winget-pkgs belegt; `note` = Hinweis in Zeile und Sheet, z. B. WizTree-Lizenz), eigene IDs nur aus Presets und nur nach
  `valid_custom_id`. Argumente nur aus `ALLOWED_FLAGS`, nie `FORBIDDEN` (geprüft im Test **und** zur Laufzeit).
  Ergebnis nur über den Exit-Code (`exit_outcome`, Codes aus winget-cli `returnCodes.md`), Ausgabe nur bereinigt angezeigt,
  nie gespeichert/protokolliert. Zeitlimit 15 Min pro Paket.
- **Updates:** nur `BeginSearch("IsInstalled=0 and IsHidden=0")` + `RequestAbort`; nie Download/Installation.
  `ms-settings:windowsupdate-action` wird nicht verwendet (Wirkung unter Windows 11 nicht belegt).
- **Presets:** `setup/presets.rs` – Format `format` (Pflicht, versioniert), `name`, `beschreibung`, `einstellungen [{id, wert}]`,
  `apps_entfernen [id]`, `programme [{id}]`. Max. 256 KB / 500 Einträge; Unbekanntes → `skipped`. Ordner `Presets` im Datenordner,
  Dateinamen nur Buchstaben/Ziffern/Leerzeichen/`. _ -`, nie überschreiben ohne Rückfrage, Import schreibt die geprüfte Fassung neu.
  Erlaubt: Einstellungen von Einrichten und Windows-Extras (`settings::allowed_in_setup`) – nie Energie, Effekte, Autostart, Modi.
- **Protokoll:** `setup-log.json`, Gerät + Benutzer (gleicher Hash wie Snapshots), max. 200 pro Besitzer, fremde Einträge ausgeblendet
  und gezählt, Texte bereinigt (`log::sanitize`: keine Pfade/Befehle). Jeder ausgeführte Schritt wird sofort eingetragen.
- **Bericht „Einrichtung“** (order 55): verwaltete Einstellungen, installierte Apps der Liste, winget (Version), letzte Einträge des
  Protokolls ohne Gründe und ohne Sekunden. Liest nur.
- **Öffnen-Ziele** neu in `checks/open.rs`: `privacy`, `language`, `appinstaller` (Store-Link von der Learn-Seite zu winget).
- **Von Hand installieren (Etappe 6):** `HAND_INSTALL` in `setuputil.ts` (Sophos Endpoint, Sophos Connect, STARFACE App,
  Microsoft PC Manager) – Sys-Conf installiert diese nie, keine Häkchen, nie vormerkbar, nie im Preset. Knöpfe schicken nur
  Link-IDs (`links.rs`). Kein `--source msstore`, kein Umstellen der Region, keine Installer herunterladen/speichern/starten;
  Sophos-Installer kommen nie in die App, ins Repo oder in den Datenordner.
- Nicht Teil von Sys-Conf: Büro-Sperren (Spiele/Social Media/Spotify blockieren, Browser privat, Standardbenutzer), Richtlinien,
  Windows-Features, Standard-Apps, Tastaturlayout/Region, Hersteller-Software, OneDrive/Edge/Defender entfernen.

## Etappe 7: Reparaturen, Deinstallieren, Update

Alle Regeln 1–21 gelten weiter. Dazu (verbindlich):

22. **Reparaturen:** Checks ändert etwas nur über genau drei Reparaturen (`checks/repair.rs`) – nur auf Klick, mit Sheet und
    Bestätigung, danach Ergebnis, Befund neu prüfen (`checkstore.recheck`) und Eintrag im Protokoll (`setup-log.json`, Art
    `reparatur`). Einzige Ausnahmen:
    - zu **Regel 3** (Dateien löschen): nur Dateien älter als 7 Tage in festen Temp-Orten (`temp_roots`: Temp des Kontos,
      `%SystemRoot%\Temp` nur mit Adminrechten), Links/Verbindungspunkte nie folgen und nie löschen; Papierkorb nur mit eigenem
      Häkchen (Standard aus), über `SHEmptyRecycleBinW`;
    - zu **Regel 7** (externe Programme): nur `%SystemRoot%\System32\Dism.exe /Online /Cleanup-Image /RestoreHealth` und danach
      `sfc.exe /scannow`, feste Argumente, ohne Shell, nie beenden (kein Kill, kein Zeitlimit), Abbrechen nur zwischen den beiden,
      Warnung beim Schliessen, nie neu starten;
    - zu **Regel 18** (Firewall): nur **einschalten** (`INetFwPolicy2::put_FirewallEnabled(…, VARIANT_TRUE)`), danach zurücklesen.
      Nie ausschalten, keine Regeln, nichts an Ausnahmen. Ist eine fremde Firewall aktiv oder regelt eine Richtlinie die Firewall,
      gibt es keinen Knopf.
    Keine weiteren Reparaturen ohne Auftrag.
23. **Deinstallieren** (`uninstall.rs`): nur feste Orte von Sys-Conf selbst (Datenordner, WebView2-Ordner, Temp-Ordner, eigener
    Autostart-Wert, `uninstall.exe` im Installationsordner), nur auf Klick mit Bestätigung, **kein Pfad vom Frontend** (es schickt
    nur zwei Häkchen). Ausdrückliche Ausnahme zu Regel 3. Junctions/Symlinks nie folgen. Portabel: nichts unter dem Ordner der exe
    (der Stick bleibt unangetastet). Gemeinsame Orte nur, wenn kein installiertes Sys-Conf sie braucht. PawnIO zuerst – scheitert
    das, wird nichts gelöscht. Der WebView2-Ordner wird erst nach dem Beenden gelöscht (`on_exit`), ohne cmd/PowerShell.
    Das Sheet nennt, was übrig bleibt („Änderungen an Windows … bleiben. Die Daten für Rückgängig werden mit gelöscht.“).
24. **Update** (`update.rs`): nur Releases des eigenen Repos (`API_URL`), nur https, nur `API_HOSTS`/`DOWNLOAD_HOSTS`,
    höchstens 100 MB, nur mit geprüftem SHA-256 aus dem Feld `digest` (fehlt er → kein Download), keine ältere oder gleiche
    Version, Datei je Installationsart (`pick_asset`). Zuerst `.part`, nie eine vorhandene Datei überschreiben, Internet-
    Markierung (`Zone.Identifier`, ZoneId=3). **Nie ausführen** – der Benutzer startet den Installer selbst.

## Leistung (Laufzeit)
- **Nichts im Hintergrund messen, wenn die Seite nicht offen ist.** Seiten mit Timern bekommen `activate()/deactivate()`
  (Module über `lifecycle` in `main.ts`, Netz-Bereiche über `lifecycle` in `views/net.ts`, Kompaktansicht eigens).
  Timer als `setTimeout`-Kette mit Generationszähler.
- Gilt auch für Temps (siehe oben): Polling nur, solange die Seite sichtbar ist.
- **Ausdrückliche Ausnahmen:** der **Ping-Monitor** (läuft im Backend-Thread weiter, bis man ihn stoppt; Statusleiste
  zeigt das an) und der **Update-Check** beim Start (1× pro 24 h).
- Parallelität begrenzen (`icmp::parallel_map`). Viele kurze Pings nur über `icmp.rs`, nie ping.exe.
- Blockierende Backend-Arbeit über `spawn_blocking` (`blocking()` in lib.rs).

## Windows 10 und 11
- Offiziell: **Windows 10 22H2 x64 (Build 19045) und Windows 11.** `winver::describe` → `supported`.
- Version immer über `get_windows_version` (RtlGetVersion, nicht GetVersionEx; `ProductName` lügt unter Win 11).
  Frontend: `state.windows` (`isWin11` = Build ≥ 22000). Nur-Win-11-Funktionen mit `winOnly11()` ausgrauen.
- Texte so schreiben, dass sie unter beiden Versionen stimmen (Menüpfade unterscheiden sich: z. B.
  Win 11 „Datenschutz und Sicherheit → Standort“, Win 10 „Datenschutz → Position“).
- WebView2: Prüfung in `webview2.rs` vor dem Fenster; Installer mit `webviewInstallMode: downloadBootstrapper`.

## Portabler Modus
- Ordner **`Sys-Conf-Daten`** neben `sys-conf.exe` → config.json und WebView2-Daten (`Sys-Conf-Daten\WebView2`) dort.
  Ohne Ordner: `%APPDATA%\Sys-Conf` + WebView2-Standard (`%LOCALAPPDATA%\app.sysconf.desktop`).
- Entscheidung einmal beim Start (`paths::location()`), Ordner per Schreibtest geprüft; nicht beschreibbar →
  Hinweis + Rückfall auf %APPDATA%. Logik `paths::decide` ist getestet.
- Das Hauptfenster erzeugt `lib.rs` selbst (`"create": false` in tauri.conf.json), nur so lässt sich der
  WebView2-Ordner setzen. Neue Fenster genauso bauen.
- Im portablen Modus **kein Autostart** (Backend lehnt ab, UI zeigt Hinweis).
- Berichte: Standardordner im portablen Modus `Sys-Conf-Daten\Berichte` (wird bei Bedarf angelegt), sonst „Dokumente“.
- Daten, die mitreisen sollen, gehören in config.json (über `config.rs`, streng prüfen) oder localStorage – nie
  irgendwo sonst ins Profil schreiben. Ausnahmen (eigene Dateien im selben Datenordner): der Verlauf des Moduls Leistung
  (`perf-history.json`, siehe `perf/snapshot.rs`), das Protokoll von Einrichten (`setup-log.json`, `setup/log.rs`) und der
  Ordner `Presets` (`*.sysconf-preset.json`, `setup/presets.rs`).
- Release: `Sys-Conf_<version>_portable.zip` mit `sys-conf.exe` + leerem `Sys-Conf-Daten`.
- **Release-Ablauf (Etappe 7):** Lino legt das Release auf der GitHub-Website an (Tag `v<version>` auf `main`, kein Bindestrich,
  keine Vorabversion) → Workflow `build.yml` läuft auf `release: published`, prüft Tag ↔ Version, baut und hängt genau die drei
  Dateien (`…_x64-setup.exe`, `…_portable.zip`, `sys-conf.exe`) mit `gh release upload --clobber` an DIESES Release.
  Kein Release aus Tags, keine Signatur. Scheitert der Workflow: Release + Tag löschen, beheben, neu anlegen.

## Daten und Einstellungen
- Dauerhafte Daten, die das Backend kennen muss (Monitor-Ziele, WoL-Geräte, IP-Profile, `closeToTray`): config.json
  über `config.rs` – nie direkt schreiben. Beim Speichern streng prüfen, beim Laden Ungültiges verwerfen.
- Reine Anzeige-Einstellungen (Schriftgrösse, Ping-Ziel, Konsole, Start-Ansicht, Update-Check): localStorage
  (`settings.ts`, Präfix `sysconf.`).
- Identifier `app.sysconf.desktop` – getrennt von Net-Conf (eigene WebView-Daten, eigener Config-Ordner,
  Autostart-Wert „Sys-Conf“). Beide Apps können parallel laufen.

## Tastatur und Befehlspalette
- Strg+K Palette (gesperrt, solange ein Dialog offen ist) · Strg+1…7 Module · Strg+, Einstellungen · F5 neu laden
  (im Modul Infos: offenen Reiter neu lesen, in der Übersicht: Karten neu lesen) ·
  Alt+←/→ Verlauf · Strg +/−/0 Schrift. F1–F10 lösen nie WebView-Funktionen aus (preventDefault).
- **F-Tasten gehören dem offenen Modul:** im Netz F1 Adapter, F2 Aktionen, F3 Tests, F4 Tabellen, F6 LAN, F7 WLAN,
  F8 Traffic, F9 Werkzeuge (nochmal = nächster Unter-Reiter). Infos: F1 System, F2 Hardware, F3 Laufwerke, F4 Akku,
  F6 Software. Temps: F5 misst sofort neu (keine Reiter). Checks: F5 = „Prüfung starten“ (ausdrücklicher Tastendruck).
  Leistung: F5 liest den Zustand neu (ändert nie etwas); Palette „Modus … vormerken“ merkt nur vor, wendet nie an.
  Einrichten: F1 Apps entfernen, F2 Einstellungen, F3 Programme, F4 Updates, F5 liest neu; Palette „Preset vormerken …“ merkt
  nur vor, wendet nie an. Spätere Module dürfen F-Tasten für ihre Reiter nutzen (F5 bleibt „Aktualisieren“).
- Registry (`src/registry.ts`): `registerCommand({ id, title, category, hint?, keywords?, param?, visible?, run })`,
  Kategorien `SEITE AKTION TEST TOOL EINSTELLUNG`. **Jede Seite meldet ihre Befehle selbst an.**
  `run` ruft dieselbe Funktion wie der Button (mit Admin-Hinweis und Bestätigung); die Palette schliesst sich vor `run`.
  Parameter-Befehle: `ping`, `traceroute`, `nslookup`, `wol`, `subnet`, `profil`, `software` (`validate` = dieselbe Prüfung wie die Seite).
- Neue Tauri-Commands: in `lib.rs` (`generate_handler!`) registrieren und in `src/api.ts` + Mock ergänzen.
- Version an drei Stellen: `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` (Workflow prüft beim Tag).

## Modul Netz – Regeln aus Net-Conf (gelten unverändert)
- **Nie** den Text von `ipconfig` parsen (sprachabhängig) → Windows-API.
- Ping-Anzahl nur aus `PING_COUNTS` (2, 4, 8, 16, 32) oder `null` = `ping -t`. Der Ping-Test bleibt bei ping.exe
  (echte Windows-Ausgabe), alle anderen Pings über `icmp.rs`.
- Die runId vergibt das Frontend. Werkzeuge ohne eigenen Prozess protokollieren mit `logToConsole()`.
- **Aktionen (Whitelist):** Frontend schickt nur `run_action(runId, action, adapter)`; Programme/Argumente nur in
  `actions.rs`, Anzeige-Daten in `src/actions.ts` (beide anpassen). netsh in Positionsform, Adaptername als eigenes
  Argument. Scheitert ein Schritt, laufen nur noch `restore`-Schritte nach einem `disruptive`-Schritt (`execute_steps`).
  [!]-Aktionen mit `confirmDialog({ danger: true })`, Reparatur-Aktionen melden „Neustart erforderlich“.
- **IP-Profile:** Frontend schickt nur den Profilnamen; Backend liest config.json, prüft erneut (`check_profile`),
  findet den Adapter per MAC. Vorschau alt → neu + netsh-Befehle, Admin nötig. Sicherheitsnetz: vorher sichern,
  30 s Countdown, nur `ip_profile_keep` behält; sonst, bei Fehler oder beim Beenden stellt **das Backend** wieder her
  (`IpGuard::revert_and_wait`). Immer nur eine IP-Änderung gleichzeitig.
- **LAN-Scan/WoL:** kein frei wählbarer Bereich; nur eigenes privates Netz (RFC 1918 + 169.254/16) bis **/22**
  (`lan::scan_range`, gespiegelt in `netutil.scanBlockReason`). Ein Scan gleichzeitig. Hinweis „Nur im eigenen bzw.
  erlaubten Netz verwenden.“ WoL: MAC im Backend prüfen, nur Broadcast über einen echten Adapter, UDP 9.
- **WLAN:** kein `netsh wlan`, alles über wlanapi. Frontend schickt Interface-GUID (verglichen), Profilnamen (exakt),
  für neue Netze SSID + Passwort + Sicherheit. **Passwort nie loggen/speichern**, nach Gebrauch überschreiben
  (`wipe_string/wipe_wide`), `WifiConnectRequest` ohne `Debug`. XML-Escaping in `wifiprofile.rs`. Gescheiterte
  Verbindung hinterlässt kein Profil mit falschem Passwort. 802.1X/WEP/WPA1/OWE nicht unterstützt. GPO-Profile tabu.
  Trennen/Vergessen = [!] mit Bestätigung. Standort-Hinweis (`wifi::LOCATION_HINT`) für Win 10 und 11 formuliert.
- **Traffic/Verbindungen:** nur bei offener Seite; Zähler-Reset → Lücke; max. 500 Zeilen; bewusst kein „Prozess beenden“.
- **Graphen** (Ping, Traffic, WLAN-Signal): `StepScale` aus `pingscale.ts`, Nullpunkt fest, Hysterese (wächst sofort,
  schrumpft nach 10 Messungen ≤ 80 %), Canvas, Farben `--graph-bar/--graph-base/--graph-lost`. Statistik nie glätten.
- **Health-Check:** 6 Stufen, fehlende Pings erst am Ende bewerten (ICMP blockiert ≠ Fehler).
- **Monitor:** max. 20 Ziele, DOWN nach 2 Timeouts, Log max. 500, Ziele in config.json.
- **Tray/Kompaktmodus/Autostart** (`desktop.rs`): Der Toolbar-Knopf „Kompakt“ steht in den Modulen Netz und Temps (Etappe 7:
  zwei Kompaktansichten; aus Temps kommt die Temps-Ansicht, sonst Netz; es misst immer nur die sichtbare, `compactPollers`);
  Palette und Tray-Menü bieten den Kompaktmodus überall an. Fenster startet unsichtbar, ausser mit `--tray` (nur wenn Tray-Icon
  klappt). Kompakt = dasselbe Fenster 380×260 (Temps 380×280, `compact_size` ↔ `COMPACT_SIZE`), immer im Vordergrund, Geometrie merken. Autostart `"<exe>" --tray`,
  immer ohne Adminrechte.

## Ideen für später (NICHT bauen ohne Auftrag)
- Netz: mehrere IPv4/IPv6 in IP-Profilen, Verlauf pro Prozess (ETW), OWE/WPA3-Übergang, OUI-Hersteller (< 300 KB
  Tabelle), IPv6 im ICMP-Modul, Langzeitmessung mit CSV-Export, Ergebnisse als Ticket-Text.
- Dunkler Modus (eigene Variablen-Gruppe in `:root`, Test erweitern).
