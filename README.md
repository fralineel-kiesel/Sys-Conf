# Sys-Conf

Schweizer Taschenmesser für die Arbeit an Windows-PCs – vor allem Firmen-Laptops, schwache Desktops und Mini-PCs (Intel und AMD).
Portabel, schnell und leicht: eine kleine `.exe`, wenig RAM, Start in unter einer Sekunde.

Was drin ist: Geräte-Infos mit Seriennummer und Bericht, Temperaturen, Diagnose mit Ampel (und drei Reparaturen), Leistungs- und Energieeinstellungen mit Rückgängig, Einrichten frischer Laptops (Apps entfernen, Datenschutz, Programme über winget) und alle Netzwerk-Werkzeuge aus Net-Conf. Die Oberfläche erinnert an Mac OS X 10.4–10.6, in reinem CSS nachgebaut – mit Fensterknöpfen rechts, wie unter Windows gewohnt.

**[→ Neueste Version herunterladen](https://github.com/fralineel-kiesel/sys-conf/releases/latest)**

## Herunterladen – welche Datei?

Unter [Releases → neueste Version](https://github.com/fralineel-kiesel/sys-conf/releases/latest) liegen drei Dateien. Du brauchst nur **eine** davon:

| Datei | Für wen | Wo bleiben die Daten? |
|---|---|---|
| `Sys-Conf_<Version>_x64-setup.exe` | **Installer** – für den eigenen PC. Installiert nur für dein Konto (keine Adminrechte nötig), mit Startmenü-Eintrag und Deinstallation unter „Apps“. Lädt die WebView2 Runtime bei Bedarf selbst nach. | `%APPDATA%\Sys-Conf` |
| `Sys-Conf_<Version>_portable.zip` | **USB-Stick** – für die Arbeit an fremden PCs. Entpacken, `sys-conf.exe` starten. Der mitgelieferte leere Ordner `Sys-Conf-Daten` sorgt dafür, dass alles neben der exe bleibt. | `Sys-Conf-Daten` neben der exe |
| `sys-conf.exe` | **Nur die exe** – ohne Installer und ohne Daten-Ordner, z. B. zum schnellen Ausprobieren. | `%APPDATA%\Sys-Conf` |

Im Zweifel: **portabel**. Dann bleibt auf dem PC fast nichts zurück.

## Voraussetzungen

- **Windows 10 22H2 (64 Bit)** oder **Windows 11**. Ältere Versionen werden nicht unterstützt.
- **Microsoft Edge WebView2 Runtime.** Unter Windows 11 ist sie dabei, unter Windows 10 meistens auch. Fehlt sie, zeigt Sys-Conf beim Start eine Meldung mit Link zur offiziellen Download-Seite von Microsoft (der Installer lädt sie selbst nach).
- Kein Internet nötig. Ins Netz geht Sys-Conf nur an wenigen, genannten Stellen und immer auf deinen Anlass (siehe [Was Sys-Conf ins Internet schickt](#was-sys-conf-ins-internet-schickt)).

## Ehrlich gesagt: Die Dateien sind nicht signiert

Sys-Conf ist ein Hobby- bzw. Lehrlingsprojekt ohne Code-Signing-Zertifikat. Darum:

- **Windows SmartScreen warnt beim ersten Start wahrscheinlich** („Der Computer wurde durch Windows geschützt“ / „Unbekannter Herausgeber“). Weiter geht es mit *Weitere Informationen → Trotzdem ausführen*. Mach das nur, wenn du die Datei selbst von der Release-Seite oben geladen hast.
- Manche Virenscanner sind bei unsignierten Programmen misstrauisch. Die Dateien entstehen automatisch in GitHub Actions aus dem Quelltext in diesem Repository (Workflow `.github/workflows/build.yml`).
- **Auf Firmen-PCs gelten die Regeln der IT.** Darfst du dort keine fremden Programme starten, dann startest du Sys-Conf auch nicht. Viele Einstellungen sind auf Firmen-PCs per Richtlinie festgelegt – Sys-Conf zeigt sie gesperrt an und versucht nie, sie zu umgehen.

## Adminrechte

Sys-Conf startet **ohne** Adminrechte, und das meiste geht auch so (Infos, Temperaturen ausser CPU, Checks, Netz-Tests, die meisten Einstellungen). Was Adminrechte braucht, trägt das Badge **Admin** und ist sonst gedimmt – mit dem Angebot, Sys-Conf als Administrator neu zu starten („Als Admin“ in der Toolbar). Beispiele: IP/DHCP- und Adapter-Aktionen, IP-Profile, CPU-Temperatur über PawnIO, Schnellstart, Apps für alle Konten entfernen, die Reparaturen „Firewall einschalten“ und „Systemdateien prüfen“.

Ist Sys-Conf mit Adminrechten gestartet, öffnet es Webseiten trotzdem **nie** in einem Browser mit Adminrechten (sondern über den Explorer als normaler Benutzer).

## Updates

- Beim Start fragt Sys-Conf höchstens einmal pro Tag bei GitHub nach, ob es eine neuere Version gibt (abschaltbar in **Einstellungen → Updates**). Es wird dabei nichts heruntergeladen.
- Gibt es eine neue Version, lädt **„v… herunterladen“** in Einstellungen → Updates die passende Datei in deinen **Download-Ordner**: Installer, wenn Sys-Conf installiert ist, sonst ZIP bzw. exe. Sys-Conf lädt nur aus diesem Repository, nur über https, höchstens 100 MB, überschreibt nie eine vorhandene Datei und **prüft die SHA-256-Prüfsumme**, die GitHub zur Datei angibt. Stimmt sie nicht oder fehlt sie, wird die Datei gelöscht bzw. gar nicht erst geladen.
- **Sys-Conf führt die Datei nie selbst aus.** Du schliesst Sys-Conf und startest den Installer bzw. ersetzt die exe – wie, steht nach dem Download direkt darunter. Die Datei trägt die übliche Internet-Markierung, Windows fragt also wie bei jedem Download nach.
- **Ehrlich:** Die Prüfsumme schützt vor kaputten oder unterwegs veränderten Downloads – **nicht** davor, dass jemand das GitHub-Konto übernimmt und dort eine falsche Datei samt passender Prüfsumme hochlädt. Wer ganz sicher gehen will, vergleicht mit dem Quelltext oder baut selbst.

## Deinstallieren

**Am einfachsten:** In Sys-Conf **Einstellungen → Sys-Conf entfernen** (ganz unten). Das Sheet zeigt vorher genau, was gelöscht wird – und was bleibt:

- **Installiert:** Sys-Conf löscht seine Daten (`%APPDATA%\Sys-Conf`, WebView2-Daten, Temp-Ordner) und den Autostart-Eintrag und startet danach den Windows-Deinstaller (Programm, Verknüpfungen, Eintrag unter „Apps“). Den WebView2-Ordner löscht Sys-Conf erst beim Beenden, weil er bis dahin gesperrt ist.
- **Lose exe:** wie oben, nur ohne Deinstaller – die `sys-conf.exe` löschst du danach selbst.
- **Portabel:** entfernt nur Spuren auf diesem PC (`%APPDATA%\Sys-Conf`, WebView2-Daten, Temp-Ordner – aber nur, wenn kein installiertes Sys-Conf sie braucht). **Den USB-Stick fasst Sys-Conf nicht an** – den Ordner mit `sys-conf.exe` und `Sys-Conf-Daten` löschst du selbst.
- Häkchen **„PawnIO ebenfalls deinstallieren“** (nur wenn PawnIO installiert ist; vorausgewählt, wenn Sys-Conf es installiert hat): kommt zuerst; klappt es nicht, wird gar nichts gelöscht.
- Häkchen **„Eigene Presets und Protokoll als Kopie behalten“**: kopiert sie vorher nach *Dokumente\Sys-Conf Sicherung &lt;Datum&gt;*.
- **Änderungen an Windows bleiben** (Einstellungen, Modi, entfernte Apps, installierte Programme). Die Daten für Rückgängig werden mit gelöscht – vorher also in Leistung → Verlauf zurückdrehen, was du zurückhaben willst.

**Ohne Sys-Conf:** Installiert → Windows *Einstellungen → Apps → Installierte Apps → Sys-Conf → Deinstallieren* (der Windows-Deinstaller lässt `%APPDATA%\Sys-Conf` stehen; den Ordner bei Bedarf von Hand löschen). Portabel/lose → exe und Ordner löschen, dazu ggf. `%APPDATA%\Sys-Conf`, `%LOCALAPPDATA%\app.sysconf.desktop` und den Autostart-Eintrag (Task-Manager → Autostart).

## Was Sys-Conf ins Internet schickt

Nur hier, und nie ohne Anlass durch dich:

- **Update-Check** beim Start (höchstens 1× pro Tag, abschaltbar) und der **Update-Download** auf Klick – nur `api.github.com` bzw. GitHub-Downloads dieses Repositorys.
- **Öffentliche IP** – nur auf Klick über [ipify.org](https://www.ipify.org).
- **PawnIO** – nur nach Klick auf „PawnIO installieren …“ und Bestätigung (offizieller Installer von GitHub).
- **Modul Netz** – Ping, Traceroute, DNS-Abfrage, Port-Test usw. gehen dorthin, wohin du sie schickst.
- **winget** und **Windows Update** (nur Suchen) im Modul Einrichten – auf Klick; die Verbindungen machen winget bzw. Windows selbst.

Keine Telemetrie, keine Werbung, kein Konto.

## Was Sys-Conf kann

### Module

| Modul | Inhalt | Stand |
|---|---|---|
| **Übersicht** | Dashboard mit den wichtigsten Infos aus allen Modulen | echt befüllt: Gerät/Seriennummer, System, Temperaturen, Netzwerk, Speicher (mit SMART-Status), Akku, letzte Checks, Leistung – seit Etappe 6 im Raster der Design-Vorlage (vier Spalten ab 1120 px Inhaltsbreite, sonst drei) |
| **Infos** | Hard- und Software, Seriennummer, Akkuzustand, Bericht-Export | **fertig** (Etappe 1) |
| **Temps** | CPU-Temperatur (über PawnIO, optional per Knopfdruck installierbar), GPU, SSD | **fertig** (Etappe 2) |
| **Netz** | alle Funktionen von Net-Conf (siehe unten) | **fertig** |
| **Checks** | Diagnose mit Ampel, Erklärung und „Was tun“, Kühlungs-Check, drei Reparaturen | **fertig** (Etappe 3, Reparaturen Etappe 7) |
| **Leistung** | Modi, Energie, visuelle Effekte, Autostart, Windows-Extras – mit Snapshot und Rückgängig | **fertig** (Etappe 4) |
| **Einrichten** | Apps entfernen, Datenschutz- und Komforteinstellungen, Programme und Browser über winget, Windows Update anstossen, Presets | **fertig** (Etappe 5, Browser Etappe 7) |

#### Infos (nur lesen)

Das Modul ändert nichts am System – es liest nur. Alles funktioniert **ohne Adminrechte**. Daten werden erst beim Öffnen eines Reiters gelesen und bleiben bis „Aktualisieren“ (F5) im Speicher; im Hintergrund wird nie neu gelesen. Klick auf einen Wert kopiert ihn.

- **System** – Hersteller, Modell, **Seriennummer** (gross, mit „Seriennummer kopieren“), Gehäusetyp, Mainboard, BIOS/UEFI, Startmodus, Secure Boot, TPM; Windows-Version, Installationsdatum, letzter Neustart und Laufzeit, Aktivierung und Lizenzart (mit den letzten 5 Zeichen des Schlüssels – der vollständige Schlüssel wird nie gelesen); Benutzer, Administrator, Domäne/Arbeitsgruppe; Sprache, Region, Zeitzone, Tastatur.
- **Hardware** – Prozessor (Kerne/Threads, bei Hybrid-CPUs P- und E-Kerne, Basistakt, Cache, Virtualisierung), Arbeitsspeicher mit Tabelle der Riegel („x von y Steckplätzen belegt“, verlöteter Speicher wird gekennzeichnet), Grafik (Treiber, Datum, Speicher; Hinweis „Kein Hersteller-Treiber“), Bildschirme.
- **Laufwerke** – physische Laufwerke (Modell, Seriennummer, Kapazität, Typ, Gesundheit laut Windows) und Volumes mit Belegung (ab 90 % gelb, ab 95 % rot). **Netzlaufwerke werden nie abgefragt** – ein getrenntes Netzlaufwerk könnte sonst alles minutenlang blockieren.
- **Akku** (nur auf Geräten mit Akku) – Zustand in % mit Einordnung, Design- und Voll-Ladekapazität, Ladezyklen, Chemie, Netzteil, Restlaufzeit.
- **Software** – installierte Programme (Uninstall-Schlüssel) mit Filter und Sortierung; Updates und Systemkomponenten auf Wunsch. Microsoft-Store-Apps sind nicht enthalten.
- Fehlt ein einzelner Wert, steht dort „nicht verfügbar“ (Grund im Tooltip). Platzhalter der Hersteller („To Be Filled By O.E.M.“, „Default string“ …) erscheinen als **„nicht hinterlegt“**.
- Tasten im Modul: F1 System · F2 Hardware · F3 Laufwerke · F4 Akku · F6 Software.

#### Temps (nur lesen, live)

Temperaturen, Auslastung und Takt – gemessen wird **nur, solange die Seite offen und sichtbar ist** (Modul gewechselt, Fenster minimiert oder verdeckt → Messung steht). Prozessor und Grafik jede Sekunde, weitere Sensoren alle 2 s, Laufwerke alle 5 s. Pro Sensor ein Verlauf der letzten 60 s und Min/Max seit dem Öffnen der Seite; „Pause“ hält Anzeige und Messung an.

- **Prozessor** – Auslastung, Takt (ca., wie im Task-Manager) und Temperatur. Die CPU-Temperatur stellt Windows nicht von sich aus bereit. Sys-Conf kann dafür die **optionale Komponente [PawnIO](https://pawnio.eu)** nutzen (siehe unten). Ohne PawnIO zeigt Sys-Conf – falls vorhanden – eine **ungefähre Systemtemperatur** aus einer ACPI-Zone (ausdrücklich nicht die CPU-Temperatur).
- **Grafik** – NVIDIA über den NVIDIA-Treiber (NVML: Temperatur, Lüfter, Takt, Last, Leistung), sonst was Windows selbst meldet (wie der Task-Manager). Integrierte Grafik teilt sich den Sensor mit der CPU.
- **Laufwerke** – Temperatur von NVMe- und SATA-Laufwerken; meldet ein Laufwerk eigene Grenzwerte, gelten diese.
- **Weitere Sensoren** (eingeklappt) – ACPI-Thermalzonen des Herstellers. **Mainboard-Lüfter kann Sys-Conf nicht anzeigen** – Windows stellt sie nicht bereit; Lüfter gibt es nur bei Grafikkarten, deren Treiber sie meldet.
- Einordnung: CPU/GPU ab 80 °C warm, ab 90 °C heiss · SSD 65/75 °C · HDD 45/55 °C.
- **SMART-Details** stehen in **Infos → Laufwerke** (pro Laufwerk aufklappbar): bei NVMe Verschleiss, Reserve, geschriebene Daten, Betriebsstunden, Medienfehler; bei SATA die wichtigsten Attribute mit Markierung (5, 197, 198).

##### PawnIO – nur nach ausdrücklichem Klick

- PawnIO ist ein **signierter Kernel-Treiber** von namazso. Sys-Conf bündelt ihn **nicht** – weder Treiber noch Installer stecken in der exe.
- Erst nach Klick auf **„PawnIO installieren …“** und Bestätigung im Dialog lädt Sys-Conf den offiziellen Installer (feste Version 2.2.0) von GitHub, prüft **SHA-256 und Signatur** und startet ihn mit Windows-Adminabfrage (UAC). Stimmt etwas nicht, wird nichts gestartet.
- **Offline:** Liegt `PawnIO_setup.exe` neben `sys-conf.exe`, bietet Sys-Conf „Lokale Datei verwenden“ an – nur genau die geprüfte Version wird akzeptiert.
- Sys-Conf liest damit nur **fest eingetragene Temperatur-Register** (Intel: MSR 0x1A2/0x1B1/0x19C, AMD Zen: SMN 0x59800) – nie schreiben, keine frei wählbaren Register. Zum Auslesen braucht es Adminrechte.
- Deinstallieren in **Einstellungen → CPU-Temperatur: PawnIO** (nur wenn Sys-Conf es installiert hat) oder unter Windows → Apps. Andere Programme (z. B. FanControl, HWiNFO-Varianten, LibreHardwareMonitor) können PawnIO ebenfalls nutzen.
- **Auf Firmen-PCs vorher mit der IT abklären.**

#### Checks (liest nur – ausser den drei Reparaturen, nur auf Klick)

Diagnose mit Ampel: **in Ordnung** (grün) · **Hinweis** (gelb) · **Problem** (rot) · **nicht prüfbar** (grau, immer mit Grund). Der Status steht immer auch als Wort da, nie nur als Farbe. Zu jedem Hinweis und Problem gibt es aufklappbar **„Was tun“** in kurzen Schritten und – wo sinnvoll – einen Knopf, der die passende Stelle in Windows öffnet (Windows Update, Speicheroptimierung, Geräte-Manager, Windows-Sicherheit, BitLocker, TPM-Verwaltung …).

- **Prüfen liest nur.** Die Prüfung ändert keine Einstellung, installiert nichts und geht **nicht ins Internet**. Netzlaufwerke werden nie angefasst. Ändern können nur die drei **Reparaturen** (siehe unten), jede auf eigenen Klick mit Bestätigung.
- **Nur auf Klick:** „Prüfung starten“ (oder F5 im Modul, Strg+K „Prüfung starten“). Nie automatisch, nie im Hintergrund. Jede Prüfung läuft einzeln mit Zeitlimit – hängt eine, wird nur ihre Zeile „nicht prüfbar“. Ein ganzer Lauf dauert meist unter 30 Sekunden; Abbrechen geht jederzeit.
- **Hardware-Zustand** – Laufwerks-Gesundheit (SMART, dieselbe Bewertung wie in Infos), Laufwerks-Temperatur, freier Platz auf dem Systemlaufwerk (Hinweis unter 15 % oder 25 GB, Problem unter 5 % oder 10 GB), Akku (wie in Infos), Arbeitsspeicher (unter 8 GB oder ab 90 % belegt).
- **Windows & Treiber** – Version noch unterstützt (Tabelle mit Stand-Datum; Windows 10 ehrlich inkl. ESU), letztes kumulatives Update (Hinweis ab 45, Problem ab 90 Tagen), ausstehender Neustart, Laufzeit ab 7 Tagen, Aktivierung, Geräte mit Fehler im Geräte-Manager, Grafik nur mit Windows-Basistreiber, unerwartete Abstürze der letzten 30 Tage.
- **Sicherheit** – Virenschutz und Firewall (laut Windows-Sicherheitscenter), BitLocker auf dem Systemlaufwerk, Secure Boot, TPM. **Wiederherstellungsschlüssel von BitLocker liest Sys-Conf nie.**
- **Windows-11-Bereitschaft** – Prozessor (vorsichtige Zuordnung zur Liste von Microsoft), Arbeitsspeicher, Systemlaufwerk, UEFI/Secure Boot, TPM 2.0, Grafiktreiber (WDDM 2.0). Unter Windows 10 ein Eintrag in der Zusammenfassung; unter Windows 11 eingeklappt und nur zur Information.
- Ohne Adminrechte sind einzelne Prüfungen eingeschränkt (z. B. SMART bei SATA, BitLocker-Rückfall) – sie zeigen „nur mit Adminrechten“ mit Neustart-Angebot.
- Das letzte Ergebnis wird **an dieses Gerät gebunden** gespeichert (Hash der MachineGuid, keine Seriennummer). Auf dem USB-Stick (portabel) sieht PC 2 nie das Ergebnis von PC 1. Die Übersicht zeigt es in der Karte „Letzte Checks“, der Bericht im Abschnitt „Prüfungen“ (der Bericht startet nie selbst eine Prüfung).

##### Kühlungs-Check

Eigene Karte unten im Modul, eigener Knopf – nie Teil von „Prüfung starten“. Lastet den Prozessor 1, 3 oder 5 Minuten voll aus (davor 10 s Ruhewert, danach 30 s Abkühlen) und zeigt Temperatur und Takt live. Bewertet werden Höchstwert, Mittel unter Last und – bei Intel – wie oft der Prozessor wegen Hitze gedrosselt hat. 1 Minute findet nur grobe Probleme.

- Braucht die CPU-Temperatur (PawnIO und Adminrechte); sonst ist der Knopf gesperrt und sagt warum.
- Bricht **sofort** ab bei: Abbrechen, Modulwechsel, Kompaktmodus, Fenster minimiert/verdeckt, Beenden, Energiesparen/Ruhezustand, mehrmals nicht lesbarer Temperatur oder wenn der Prozessor 10 s lang an seiner Grenze ist (Intel: TjMax − 2 °C, AMD: 98 °C). Reagiert die Oberfläche 5 s nicht mehr, stoppt das Backend die Last selbst.
- Auf Akku warnt der Start-Dialog (viele Notebooks drosseln auf Akku absichtlich). Dünne Notebooks werden unter Volllast oft sehr warm – das ist nicht automatisch ein Defekt.

##### Reparaturen (genau drei, nur auf Klick)

Bei passenden Befunden steht unter „Was tun“ ein Knopf, alle drei stehen ausserdem in der eingeklappten Karte **Reparaturen** unten im Modul. Ablauf immer gleich: Sheet mit genau dem, was passiert → Bestätigung → Fortschritt → Ergebnis → der Befund wird neu geprüft → Eintrag im Protokoll (wie Einrichten).

- **Temporäre Dateien aufräumen** – löscht nur Dateien, die **älter als 7 Tage** sind, und nur in festen Ordnern: dein Temp-Ordner und (mit Adminrechten) `C:\Windows\Temp`. Vorher zeigt das Sheet Anzahl und Grösse. Verknüpfungen und Links werden nie verfolgt, gesperrte Dateien übersprungen. Den **Papierkorb leeren** gibt es als eigenes Häkchen (standardmässig aus).
- **Firewall einschalten** – schaltet die Windows-Firewall für ausgeschaltete Netzwerkprofile (Domäne, Privat, Öffentlich) **ein** – nie aus, keine Regeln. Läuft eine andere Firewall oder ist die Firewall per Richtlinie geregelt, gibt es keinen Knopf. Nach dem Einschalten liest Sys-Conf den Zustand zurück. Braucht Adminrechte.
- **Systemdateien prüfen** – startet nacheinander `DISM /Online /Cleanup-Image /RestoreHealth` und `sfc /scannow` (feste Befehle, Ausgabe live). Dauert meist 15 bis 45 Minuten, braucht Adminrechte und lädt über Windows Update eventuell Dateien nach. Abbrechen geht nur **zwischen** den beiden (ein laufendes DISM/SFC wird nie abgewürgt); beim Schliessen warnt Sys-Conf. Sys-Conf startet nie neu – braucht es einen Neustart, steht das im Ergebnis.

##### Was Checks nicht prüft bzw. nicht wissen kann

- Keine Online-Suche nach Updates, keine weiteren Reparaturen (kein `chkdsk`), kein RAM-Test, kein Benchmark, keine Grafik-Last, keine Netzwerk-Prüfungen (dafür: Netz → Tests/Health-Check).
- Ob ein Treiber „der neuste“ ist, weiss Sys-Conf nicht (dafür bräuchte es eine Online-Abfrage) – geprüft wird nur, ob Geräte funktionieren und ob ein echter Grafiktreiber läuft.
- Ein hartes Ausschalten (Knopf lange drücken) sieht im Ereignisprotokoll genau gleich aus wie ein Absturz.
- Ob ein Windows-10-Gerät im ESU-Programm ist, lässt sich nicht sicher erkennen – Sys-Conf schliesst es aus kürzlichen Sicherheitsupdates.
- Die Support-Tabelle der Windows-Versionen hat ein Stand-Datum; neuere Builds und LTSC-Versionen gelten nie als abgelaufen, sondern als „nicht prüfbar“.
- Die Windows-11-Bereitschaft ist eine vorsichtige Einschätzung, keine offizielle Freigabe – im Zweifel „unklar“.

#### Leistung (ändert Einstellungen – immer mit Vorschau und Rückgängig)

Das erste Modul, das etwas verändert. Darum gilt: **Ein Klick merkt nur vor.** Geändert wird erst nach **„Anwenden …“** – vorher zeigt ein Sheet genau, was sich ändert (jetzt → neu, mit Hinweisen wie „braucht Adminrechte“, „wirkt nach erneuter Anmeldung“, „durch Richtlinie gesperrt“).

- **Modi** Sparsam · Ausgewogen · Leistung – eine feste Liste von Zielwerten für **Energiemodus und visuelle Effekte**, sonst nichts. „Leistung“ gilt bewusst auch im Akkubetrieb (Hinweis auf Laptops). Unter „Aktuell:“ steht, welchem Modus die Einstellungen entsprechen, sonst „Benutzerdefiniert“.
- **Energie** – Windows-Energiemodus (Windows 11), Energiesparplan (nur Auswahl unter vorhandenen Plänen), Bildschirm aus / Standby nach (Netz und Akku), Schnellstart (nur mit Adminrechten). Unter Windows 10 gibt es den Energiemodus nicht – dort stellen die Modi den Energiesparplan um (wenn es ihn gibt; Sys-Conf legt keine Pläne an).
- **Visuelle Effekte** – Animationen, Schatten, Ein-/Ausblenden, Fensterinhalt beim Ziehen, Transparenz. Geändert über die offizielle Windows-Funktion (`SystemParametersInfo`), nie über `VisualFXSetting` oder `UserPreferencesMask`. Gilt nur für dein Konto. „Schriftarten glätten“ wird nur angezeigt.
- **Autostart-Programme** – was beim Anmelden startet (Run-Schlüssel und Startordner), mit Hersteller, Quelle und Hinweis „Datei fehlt“. Aus-/Einschalten **wie im Task-Manager** – es wird nie etwas gelöscht. Einträge für alle Benutzer brauchen Adminrechte; Windows-Sicherheit und Sys-Conf selbst sind geschützt. Geplante Aufgaben, Store-Apps und Dienste zeigt der Task-Manager (Knopf).
- **Windows-Extras** – „Vorgeschlagene Inhalte in den Einstellungen“ und Spielmodus (Windows 11). Hintergrund-Apps: nur ein Knopf zur Windows-Einstellung.

**Was Sys-Conf nicht ändert:** keine Dienste, keine Prozesse, keine Dateien, keine geplanten Aufgaben, keine Richtlinien, kein Ruhezustand, keine Prozessor-Energieverwaltung, keine Energiepläne anlegen/löschen. Kein PowerShell, kein `powercfg`, kein `reg.exe`. Sys-Conf startet den Explorer nie neu und meldet nie ab.

**Rückgängig:** Vor jeder Änderung sichert Sys-Conf **alle** Einstellungen, die es verwaltet (auch „nicht gesetzt“) – klappt die Sicherung nicht, wird nichts geändert. Nach dem Anwenden: Ergebnis je Einstellung und **[Rückgängig]**; im Kopf „Rückgängig: … vom …“ und **[Verlauf]** mit den letzten 10 Änderungen. Auch Wiederherstellen zeigt zuerst eine Vorschau und legt selbst wieder eine Sicherung an. Sys-Conf merkt sich nur die Einstellungen, die es selbst ändern kann – das ist kein Windows-Wiederherstellungspunkt. Die Sicherungen liegen in `perf-history.json` im Datenordner und gelten nur für **dieses Gerät und diesen Windows-Benutzer** (auf dem USB-Stick sieht PC 2 die Sicherungen von PC 1 nicht). Hat sich seit der letzten Änderung etwas verstellt (Windows, Update, Richtlinie, du selbst), erscheint ein Hinweis – Sys-Conf korrigiert nichts von sich aus.

> **Firmen-PCs:** Viele Einstellungen sind dort per Gruppenrichtlinie festgelegt – solche Zeilen sind gesperrt, Sys-Conf versucht nie, sie zu umgehen. Energiesparplan und Zeitlimits gelten für den ganzen PC (so speichert Windows sie). Im Zweifel vorher mit der IT abklären.

#### Einrichten (für frisch aufgesetzte Rechner)

Vorinstallierte Apps entfernen, Datenschutz- und Komforteinstellungen setzen, Programme installieren, Windows Update anstossen – und das Ganze als **Preset** (Datei, auch auf dem USB-Stick) auf jedem neuen Laptop mit einem Klick **vormerken**. Wie bei Leistung gilt: **Nichts passiert, bis du auf „Anwenden“ klickst.** Ein Sheet zeigt vorher alles, in drei Gruppen:

| Gruppe | Was | Rückgängig? |
|---|---|---|
| **Einstellungen** | Werbe-ID, individuelle Erlebnisse, Freihand-/Eingabeerkennung, Sprachliste für Websites, App-Starts merken; Dateiendungen, versteckte Dateien, Explorer öffnet „Dieser PC“; unter Windows 11 Taskleiste links, Suche in der Taskleiste, Aufgabenansicht-Knopf, Empfehlungen im Startmenü | **ja** – derselbe Snapshot und Verlauf wie Leistung |
| **Apps entfernen** | nur Apps einer festen Liste (z. B. Solitaire, News, Wetter, Tipps, Clipchamp, Teams privat, Feedback-Hub, Xbox, Copilot) | **nein** – im Microsoft Store wieder installierbar |
| **Programme installieren** | kuratierte Liste über winget – oben eine einklappbare Gruppe **Browser** (Chrome, Firefox auf Deutsch, Mullvad Browser, Helium, Vivaldi, Brave, DuckDuckGo, je mit Link zur Herstellerseite), darunter 7-Zip, VLC, Thunderbird, Notepad++, Acrobat Reader, LibreOffice, PowerToys, Windows Terminal, WinDirStat, HWiNFO, WizTree, Everything, iTunes) und eigene winget-IDs aus Presets | **nein** – über „Installierte Apps“ deinstallieren |

Für Apps und Programme braucht es je ein **Häkchen** („Ich weiss, dass dies nicht über Sys-Conf rückgängig gemacht wird“), für Programme zusätzlich die **Zustimmung zu den Lizenzbedingungen** – nur dann gibt Sys-Conf winget `--accept-package-agreements --accept-source-agreements` mit. Ausgeführt wird in dieser Reihenfolge, abbrechbar zwischen zwei Schritten (nie mitten in einer Installation). Danach: Ergebnis je Schritt (erledigt, schon erledigt, übersprungen, fehlgeschlagen, Neustart nötig) und ein Eintrag im **Protokoll**.

**Was Einrichten nicht ändert:** keine Richtlinien (nichts unter `HKLM\SOFTWARE\Policies`), nichts an Defender, Firewall (einschalten kann nur die Reparatur in Checks), UAC, SmartScreen oder den Windows-Update-Einstellungen, keine Standard-Apps, kein Tastaturlayout, keine Region. Nie entfernt werden Microsoft Store, App Installer (enthält winget), Windows-Sicherheit, Terminal, Einstellungen, Edge/WebView2, Frameworks und Systempakete. Keine Hersteller-Software, kein OneDrive. Sys-Conf startet den Explorer nie neu, meldet nie ab und startet nie neu – auch nicht, wenn ein Programm einen Neustart verlangt.

- **Mehrere Benutzerkonten:** Die Einstellungen gelten nur für das Konto, unter dem Sys-Conf läuft. Apps entfernt Sys-Conf standardmässig **nur für dein Konto**; „Für alle Konten und neue Konten verhindern“ braucht Adminrechte. **Grosse Windows-Updates (Funktionsupdates) können einzelne Apps wieder bereitstellen.** Lehnt Windows das Entfernen ab (z. B. Copilot auf manchen Versionen), steht das ehrlich im Ergebnis.
- **winget und der App Installer:** winget gehört zum „App Installer“ aus dem Microsoft Store und ist pro Benutzer registriert. Er fehlt z. B. unter Windows 10 ohne App Installer, in der Windows-Sandbox oder in einem Konto, das sich noch nie angemeldet hat. Läuft Sys-Conf unter einem anderen Administratorkonto (Passwort-Abfrage statt Bestätigung), gilt das winget dieses Kontos. Sys-Conf installiert den App Installer nicht selbst – es gibt nur einen Knopf zur Store-Seite. Das Netzwerk benutzt allein winget; Sys-Conf macht selbst keine Anfragen.
- **Updates:** Sys-Conf **sucht nur** (Windows Update Agent, nur auf Klick, abbrechbar) und zeigt Titel, KB-Nummer, Art, ungefähre Grösse und „Neustart nötig“. Installieren übernimmt Windows Update – dafür gibt es [Windows Update öffnen] und [Updateverlauf öffnen].
- **WizTree** ist nur privat gratis – in Firmen braucht es laut Hersteller eine Lizenz (Supporter-Code) pro Standort. Der Hinweis steht in der Zeile und im Anwenden-Sheet. **iTunes:** Apple empfiehlt unter Windows die Apps Apple Music, Apple TV und Apple-Geräte aus dem Store; iTunes noch für Podcasts und Hörbücher.
- **Von Hand installieren** (unter der winget-Liste): Sophos Endpoint (Sophos Central), Sophos Connect (VPN-Portal der Firewall), STARFACE App (Produktseite und offizielle Versionsübersicht), Microsoft PC Manager (Microsoft Store). Diese Programme **installiert Sys-Conf nicht** – es öffnet nur die offizielle Seite aus einer festen Liste. Keine Häkchen, nichts davon lässt sich vormerken oder in ein Preset schreiben. Läuft Sys-Conf als Administrator, öffnet der Explorer die Seite – der Browser läuft **nie mit Adminrechten**; klappt das nicht, zeigt Sys-Conf die Adresse mit „Kopieren“.
- **Firmen-PCs:** Durch Richtlinie festgelegte Einstellungen sind gesperrt; winget kann durch Richtlinien blockiert sein (dann steht das im Ergebnis). Im Zweifel vorher mit der IT abklären.

**Presets** sind kleine JSON-Dateien (`*.sysconf-preset.json`) im Ordner **`Presets`** im Datenordner (portabel `Sys-Conf-Daten\Presets`, sonst `%APPDATA%\Sys-Conf\Presets`). **Ein Preset führt nie etwas aus** – „Preset vormerken“ füllt nur die Vorgemerkt-Leiste, das Sheet zeigt danach alles, inklusive der winget-IDs. Presets enthalten nur IDs aus den Listen von Sys-Conf, keine Gerätekennung, keinen Benutzernamen, keine Pfade. Format:

```json
{
  "format": 1,
  "name": "Frischer Laptop",
  "beschreibung": "Kurzer Satz",
  "einstellungen": [ { "id": "privacy.advertising_id", "wert": false }, { "id": "taskbar.search", "wert": 1 } ],
  "apps_entfernen": [ "solitaire", "clipchamp" ],
  "programme": [ { "id": "7zip.7zip" } ]
}
```

Streng geprüft: höchstens 256 KB und 500 Einträge; unbekannte Felder, IDs und Werte (auch Pfade, Befehle, URLs) werden **nie ausgeführt**, sondern als „unbekannt, übersprungen“ gemeldet. Eigene winget-IDs müssen der Regel `Hersteller.Programm` genügen (Buchstaben, Ziffern, `. _ + -`) und sind im Sheet als „aus dem Preset, nicht von Sys-Conf geprüft“ markiert. Mitgeliefert: „Frischer Laptop (Vorschlag)“. Einstellungen der Windows-Extras aus Leistung dürfen in Presets vorkommen, Leistungsmodi und Autostart nicht (geräteabhängig).

**Protokoll:** `setup-log.json` im Datenordner, die letzten 200 Einträge pro Gerät und Benutzer, ohne Befehlszeilen, Pfade oder Ausgaben. Einträge eines anderen PCs (USB-Stick) werden ausgeblendet und nur gezählt. Quellen und Belegstufen jeder Einstellung, App und winget-ID: [`docs/einrichten-quellen.md`](docs/einrichten-quellen.md).

#### Bericht-Export

„Bericht“ in der Toolbar, „Bericht exportieren …“ in der Übersicht oder Strg+K: Abschnitte wählen (System, Hardware, Laufwerke inkl. SMART, Akku, Temperaturen, Prüfungen, Leistung & Einstellungen, Einrichtung, Netzwerk, Software), Format **HTML** (eine Datei, druckbar, ohne externe Inhalte) oder **Text** (für Tickets und Mails), dann in die Zwischenablage oder **Speichern …** (Windows-Speichern-Dialog; portabel in `Sys-Conf-Daten\Berichte`, sonst „Dokumente“).

> **Datenschutz:** Der Bericht enthält Seriennummer, Computername und Netzwerkdaten – vor dem Weitergeben prüfen. Nie enthalten sind die öffentliche IP, WLAN-Passwörter/-Schlüssel, der Produktschlüssel (auch nicht teilweise) und Befehlszeilen von Autostart-Programmen (nur der Programmpfad). Der Export ändert nie etwas.

#### Netz (aus Net-Conf übernommen)

- **Adapter** – Schnellüberblick (Hostname, primärer Adapter mit IP, Gateway, DNS) und eine Karte pro Adapter (IPv4/IPv6, Gateway, DNS, DHCP, Lease, MAC …), beim WLAN-Adapter zusätzlich SSID, Signal, Kanal/Band und Sicherheit. Öffentliche IP auf Knopfdruck. Klick auf einen Wert kopiert ihn.
- **Aktionen** – IP/DHCP (freigeben, erneuern, Release + Renew, voller Refresh), DNS (Cache leeren/anzeigen, neu registrieren), ARP- und NetBIOS-Cache, Adapter neu starten, Winsock/TCP-IP zurücksetzen. Abläufe zeigen ihre Schritte und lassen sich abbrechen.
- **Tests** – Ping (2–32 Pakete oder unbegrenzt) mit Live-Statistik und Graph, Traceroute, DNS-Abfrage (wie nslookup), Port-Test, **Health-Check** (Adapter → IP → Gateway → DNS → Internet, mit deutscher Diagnose) und **Ping-Monitor** (bis 20 Ziele, läuft im Hintergrund weiter).
- **Tabellen** – ARP- und Routing-Tabelle mit Filter.
- **LAN** – Scanner für das eigene Subnetz (nur eigene private Netze bis /22) und **Wake-on-LAN** mit Geräteliste.
- **WLAN** – Verbindung live mit Signal-Graph, Netze in der Umgebung, Kanal-Belegung, gespeicherte Profile, Verbinden mit neuen Netzen (WPA2/WPA3/offen, auch versteckte).
- **Traffic** – Live-Datenrate eines Adapters (Mbit/s und MB/s) und **Verbindungen** mit Prozess (wie `netstat -ano`).
- **Werkzeuge** – **Subnetz-Rechner** (offline) und **IP-Profile** (DHCP oder feste IP per Klick, mit Vorschau alt → neu und 30-Sekunden-Sicherheitsnetz).
- **Konsole** – einklappbarer Bereich unten, zeigt die Rohausgabe aller Befehle.

#### Rund um die App

- **Befehlspalette** – **Strg+K** (oder Klick ins Suchfeld oben rechts) durchsucht alle Module, Netz-Bereiche, Aktionen, Tests und Einstellungen („Modus Leistung vormerken“ merkt nur vor, angewendet wird nie aus der Palette). Auch mit Parametern: `ping 1.1.1.1`, `traceroute example.com`, `nslookup example.com`, `wol NAS`, `subnet 10.0.0.0/22`, `profil Labor`, `software Office` (Softwareliste filtern).
- **Kompaktmodus** – kleines Fenster (immer im Vordergrund) in zwei Varianten: **Netz** (Hostname, IP, Gateway, DNS, Live-Ping) und **Temps** (CPU, Grafik, wärmstes Laufwerk). Über „Kompakt“ in der Toolbar (im Modul Netz bzw. Temps), das Tray-Menü oder Strg+K; gemessen wird nur, solange das kleine Fenster sichtbar ist.
- **Tray** – Symbol im Infobereich mit „Öffnen“, „Kompaktmodus“, „Beenden“; auf Wunsch minimiert das Schliessen in den Tray.
- **Portabler Modus** – siehe unten.
- **Updates** – Hinweis höchstens 1× pro Tag (abschaltbar), Download nur auf Klick (siehe [Updates](#updates)).
- **Sys-Conf entfernen** – in den Einstellungen ganz unten (siehe [Deinstallieren](#deinstallieren)).
- **Drittanbieter-Lizenzen** – siehe [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

**Tastenkürzel:** Strg+K Befehlspalette · Strg+1 … Strg+7 Module (Reihenfolge der Seitenleiste) · Strg+, Einstellungen · F5 neu laden · Alt+←/→ zurück/vorwärts · Strg +/−/0 Schriftgrösse.
Im Modul **Infos**: F1 System · F2 Hardware · F3 Laufwerke · F4 Akku · F6 Software. Im Modul **Netz** zusätzlich wie in Net-Conf: F1 Adapter · F2 Aktionen · F3 Tests · F4 Tabellen · F6 LAN · F7 WLAN · F8 Traffic · F9 Werkzeuge (nochmal dieselbe Taste = nächster Unter-Reiter).

## Portabler Modus

- Liegt neben `sys-conf.exe` ein Ordner **`Sys-Conf-Daten`**, speichert Sys-Conf alles dort: `config.json` (Monitor-Ziele, WoL-Geräte, IP-Profile, Tray-Einstellung) und die Daten des WebView2 (Darstellungs-Einstellungen). Auf fremden PCs bleibt so kaum etwas zurück.
- Ohne diesen Ordner: `%APPDATA%\Sys-Conf` bzw. für den WebView2 `%LOCALAPPDATA%\app.sysconf.desktop`.
- Ist der Ordner nicht beschreibbar (z. B. schreibgeschützter Stick), meldet Sys-Conf das und speichert in `%APPDATA%\Sys-Conf`.
- Im portablen Modus ist der Autostart gesperrt (ein USB-Stick steckt nicht immer).
- Presets (`Sys-Conf-Daten\Presets`), der Verlauf von Leistung und das Protokoll von Einrichten reisen mit. Verlauf und Protokoll eines anderen PCs bzw. Benutzers sind auf PC 2 nie wiederherstellbar und werden ausgeblendet; Presets funktionieren überall.
- Einstellungen → **Daten** zeigt, wo die Daten liegen, mit „Ordner öffnen“.

## Hinweise

- **Net-Conf und Sys-Conf** können gleichzeitig installiert sein und laufen – sie teilen sich weder Einstellungen noch WebView-Daten noch den Autostart-Eintrag.
- **WLAN-Details:** Ab Windows 11 24H2 gibt Windows SSID und Access-Point-Infos nur frei, wenn Desktop-Apps den Standort verwenden dürfen (*Einstellungen → Datenschutz und Sicherheit → Standort*; unter Windows 10: *Datenschutz → Position*). Ohne das zeigt Sys-Conf einen Hinweis statt der Daten.
- **Gesundheit der Laufwerke:** kommt von Windows über PowerShell (`Get-PhysicalDisk`, feste Abfrage, Zeitlimit) – nur beim Öffnen des Reiters Laufwerke bzw. auf Klick in der Übersicht, nie beim Start.
- **Öffentliche IP:** wird nur auf Klick über [ipify.org](https://www.ipify.org) abgefragt, nie automatisch.
- **Pings ohne Adminrechte:** Health-Check, Monitor, LAN-Scan und WoL-Check pingen direkt über die Windows-API (kein `ping.exe`, nur IPv4).
- **LAN-Scanner:** Nur im eigenen bzw. erlaubten Netz verwenden. Es gibt bewusst kein Feld für beliebige IP-Bereiche.
- **WLAN verbinden:** Sys-Conf legt ein normales Windows-WLAN-Profil an. Das Passwort ist beim Tippen sichtbar, geht nur an Windows und wird nirgends gespeichert oder protokolliert. Klappt die Verbindung nicht, bleibt kein Profil mit falschem Passwort zurück. Firmen-WLANs mit 802.1X werden nicht unterstützt.
- **Temps, Traffic und WLAN messen nur, solange die Seite offen ist** – im Hintergrund läuft nichts (Ausnahme: der Ping-Monitor, wenn man ihn startet).
- **IP-Profile:** Anwenden braucht Adminrechte. Vorher zeigt Sys-Conf alt → neu und die netsh-Befehle. Danach läuft ein Countdown von 30 s: Nur mit „Behalten“ bleibt die neue Konfiguration, sonst stellt Sys-Conf die vorherige automatisch wieder her (auch beim Beenden der App).
- **Autostart:** „Mit Windows starten“ trägt Sys-Conf unter `HKCU\…\Run` (Wert „Sys-Conf“) ein – nur für dich, ohne Adminrechte, startet minimiert im Tray.

Gebaut mit [Tauri v2](https://tauri.app) (Rust) und reinem TypeScript – ohne Framework, ohne Web-Fonts, ohne Installation lauffähig.


## Für Entwickler

### Selbst bauen

Voraussetzungen (Windows): [Node.js LTS](https://nodejs.org), [Rust](https://rustup.rs) und die [Tauri-Voraussetzungen](https://tauri.app/start/prerequisites/) (Visual Studio Build Tools mit „Desktopentwicklung mit C++“, WebView2).

```bash
npm ci
```

```bash
npm run tauri dev
```

```bash
npm run tauri build
```

Ergebnis:

- `src-tauri/target/release/sys-conf.exe` (portabel – für den portablen Modus einen leeren Ordner `Sys-Conf-Daten` daneben anlegen)
- `src-tauri/target/release/bundle/nsis/*-setup.exe` (Installer)

**Nur die Oberfläche ansehen (jedes Betriebssystem):** `npm run dev` und <http://localhost:1420> im Browser öffnen. Ohne Tauri läuft die App mit Testdaten („Mock-Modus“). URL-Parameter:

| Parameter | Wirkung |
|---|---|
| `?gallery=1` | **Galerie** aller Bausteine (Buttons, Karten, Segmented Control, Felder, Badges, Tabellen, Graph, Icons) |
| `?admin=1` | tut so, als liefe die App mit Adminrechten |
| `?win=10` | simuliert Windows 10 22H2 |
| `?portable=1` / `?portable=readonly` | portabler Modus / portabler Ordner nicht beschreibbar |
| `?fail=renew` | jeder Aktions-Schritt mit „renew“ scheitert (Fehlermeldungen testen) |
| `?admin=1&fail=address` | IP-Profil anwenden scheitert (sofortige Wiederherstellung) |
| `?net=offline\|apipa\|nogateway\|dnsfail\|noicmp` | Fehlerfälle für den Health-Check |
| `?wifi=none\|multi\|location` | WLAN-Randfälle |
| `?conns=many` | über 1000 Verbindungen (Grenze 500 Zeilen) |
| `?update=new\|download\|badhash\|nodigest\|private\|offline\|ratelimit` | Updates: neue Version, langsamer Download (Abbrechen testen), Prüfsumme falsch, GitHub liefert keine Prüfsumme, kein Release, offline, Abfragelimit |
| `?mode=installed\|loose` | Installationsart (mit `?portable=1` portabel) – bestimmt, welche Datei der Update-Knopf lädt |
| `?uninstall=installed\|loose\|portable\|portable-ro\|other\|fail` | Sys-Conf entfernen: installiert, lose exe, portabel, Stick schreibgeschützt, lose exe neben installiertem Sys-Conf, PawnIO-Deinstallation abgebrochen (dann nichts entfernt). Mit `?pawnio=missing\|foreign` |
| `?repair=temp-empty\|fw-policy\|fw-third\|fw-fail\|dism-fail\|slow` | Reparaturen in Checks: nichts aufzuräumen, Firewall per Richtlinie / Fremd-Firewall (kein Knopf), Einschalten nicht übernommen, DISM ohne Quelldateien, langsamer Ablauf. Firewall-Befund mit `?checks=bad` |
| `?account=other` | Sys-Conf läuft unter einem anderen Konto als dem angemeldeten (Hinweise in Entfernen und Temp-Reparatur) |
| `?info=laptop\|desktop\|minipc\|oem\|partial` | Modul Infos: Notebook (Standard), Desktop ohne Akku, Mini-PC mit verlötetem Speicher, Platzhalter der Hersteller, Werte „nicht verfügbar“/„nur mit Adminrechten“ |
| `?battery=worn\|none` | Akku bei ca. 45 % / kein Akku |
| `?serial=long` | zwei Laufwerke mit sehr langer Seriennummer und langem Modellnamen (Spalte „Gesundheit“ darf nie überdeckt werden) |
| `?software=many` | 2000 Programme (Grenze 500 Zeilen) |
| `?report=cancel\|full` | Bericht speichern: abgebrochen / Datenträger voll (im Browser wird der Bericht heruntergeladen) |
| `?temps=intel\|amd\|nvidia\|hot\|partial\|none` · `?smart=healthy\|worn\|none` | Modul Temps: Prozessor/Grafik-Varianten, Laufwerke |
| `?pawnio=missing\|ready\|reboot\|error\|busy\|foreign\|admin` | Zustand von PawnIO (auch für den Kühlungs-Check) |
| `?checks=none\|healthy\|mixed\|bad\|noadmin\|running` | Modul Checks: nie geprüft, alles gut, gemischt (Standard), viele Probleme, ohne Adminrechte, Prüfung startet sofort |
| `?cooling=idle\|running\|good\|warm\|limit\|blocked` | Kühlungs-Check: bereit, läuft (mit `?pawnio=ready&admin=1`), letztes Ergebnis gut/am Limit/Grenze erreicht, gesperrt |
| `?win11=ready\|no\|unknown` · `?ac=0` | Ergebnis der Windows-11-Bereitschaft · Gerät auf Akku (Kühlungs-Check warnt) |
| `?perf=win11\|win10\|custom\|policy\|history\|partial\|fail\|drift` | Modul Leistung: Standard, ohne Energiemodus (Plan-Rückfall), „Benutzerdefiniert“, Zeilen durch Richtlinie gesperrt, mit Verlauf, Anwenden mit Teilerfolg, Sicherung nicht schreibbar, Abweichung seit der letzten Änderung. Im Browser wird nichts geschrieben – nur ein Speicher im Frontend |
| `?autostart=many\|none\|broken` · `?extras=win10\|win11` | Autostart: viele / keine / Datei fehlt, Netzpfad, unklares Format · Windows-Extras wie unter Windows 10/11 |
| `?admin=1&links=fail` | Einrichten → Von Hand installieren: Öffnen über den Explorer klappt nicht → Adresse mit „Kopieren“ |

**Aussehen prüfen:** Screenshots der Mock-Oberfläche in 1100 × 680, 1366 × 728 und 1646 × 981 liegen unter [`docs/design/screenshots/`](docs/design/screenshots/) – die neusten in `v0.9.0/` (inkl. beider Kompaktansichten), ältere Stände daneben. Massgebend für das Aussehen ist [`docs/design/uebersicht-mockup.html`](docs/design/uebersicht-mockup.html).

**Prüfen ohne Windows:** `npm run build` (Typecheck + Build), `npm test` (Tests der Logik und des Design-Systems), `cd src-tauri && cargo test` und `cargo clippy --target x86_64-pc-windows-msvc` (typprüft den Windows-Code).

### Logo / Icons

Die Quelle ist `assets/logo.svg` (Platzhalter: zwei Schieberegler). Nach Änderungen die Icons direkt aus dem SVG neu erzeugen:

```bash
npx tauri icon assets/logo.svg -o src-tauri/icons
```

(Die erzeugten Ordner `android/` und `ios/` werden nicht gebraucht und können gelöscht werden.)

### Release veröffentlichen

**1. Version erhöhen** – in `package.json`, `src-tauri/Cargo.toml` und `src-tauri/tauri.conf.json` dieselbe Nummer eintragen (z. B. `1.0.0`, ohne Bindestrich), `npm install` und `cargo check` aktualisieren die Lockfiles, committen und in `main` mergen.

**2. Release auf der GitHub-Website anlegen:**

1. Repository öffnen → rechts **Releases** → **Draft a new release**.
2. **Choose a tag** → `v1.0.0` eintippen → **Create new tag: v1.0.0 on publish**. **Target:** `main`.
3. **Release title** z. B. `Sys-Conf 1.0.0`, Beschreibung nach Wunsch (z. B. **Generate release notes**).
4. **Set as a pre-release** *nicht* anhaken, **Set as the latest release** angehakt lassen.
5. **Publish release** klicken.

Das Veröffentlichen startet unter **Actions** den Workflow *Build* (Ereignis `release: published`). Er prüft, dass Tag und Version zusammenpassen, baut Sys-Conf und hängt **genau dieses Release** um die drei Dateien `Sys-Conf_<version>_x64-setup.exe`, `Sys-Conf_<version>_portable.zip` und `sys-conf.exe` an (ca. 10–15 Minuten). Bis dahin hat das Release noch keine Dateien – der Update-Knopf in älteren Versionen meldet in dieser Zeit „keine passende Datei“.

**Scheitert der Workflow** (z. B. Version passt nicht zum Tag): Release *und* Tag auf GitHub löschen (Releases → Release → Delete; Tags → Tag → Delete), Fehler beheben, mergen, Release neu anlegen. Einzelne Dateien nachträglich hochladen geht auch über *Actions → Build → Re-run jobs* (vorhandene Dateien werden dabei ersetzt).

> Releases mit Bindestrich im Tag (`v1.1.0-beta.1`) bzw. als *Pre-release* markierte ignoriert der Update-Check (`releases/latest` liefert sie nicht).
