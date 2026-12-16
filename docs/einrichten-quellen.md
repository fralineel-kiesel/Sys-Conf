# Modul „Einrichten“ – Quellen und Belegstufen

Stand der Recherche: 07.12.2026. Diese Datei ist verbindlich: Was hier nicht mit Stufe A oder B steht,
kommt nicht in die Whitelist (siehe `CLAUDE.md`, „Belegstufen“).

* **Stufe A** – von Microsoft dokumentiert (Learn, Policy CSP, Win32-/WinRT-Referenz). Darf rein.
* **Stufe B** – nicht dokumentiert, aber von mindestens zwei unabhängigen, etablierten Quellen gleich
  beschrieben und per Zurücklesen prüfbar. Darf rein, Vermerk „undokumentiert“.
* **Stufe C** – nur Forenwissen, eine einzige Quelle oder widersprüchlich. Kommt **nicht** rein.

Abkürzungen der Quellen:

| Kürzel | Quelle |
|---|---|
| MS-MC | Microsoft Learn: „Manage connections from Windows operating system components to Microsoft services“ (learn.microsoft.com/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services), Abschnitte 18.1, 18.2, 18.21 |
| MS-CSP | Microsoft Learn: Policy CSP (`policy-csp-privacy`, `-experience`, `-textinput`, `-search`, `-start`), jeweils Abschnitt „ADMX mapping“ (Registry-Ort der Richtlinie) |
| MS-PBR | Microsoft Learn: „Policy-based in-box app removal“ (learn.microsoft.com/windows/configuration/policy-based-inbox-app-removal/…), statische App-Liste |
| MS-VDOT | Microsoft „Virtual Desktop Optimization Tool“ (github.com/The-Virtual-Desktop-Team/Virtual-Desktop-Optimization-Tool, `2009/ConfigurationFiles/AppxPackages.json`), verlinkt aus Learn „Optimizing Windows … for VDI“ |
| W11D | Win11Debloat (github.com/Raphire/Win11Debloat, `Config/Apps.json`, `Regfiles/*.reg`) |
| WU | winutil von Chris Titus Tech (github.com/ChrisTitusTech/winutil, `config/tweaks.json`) |
| SOPH | Sophia Script for Windows (github.com/farag2/Sophia-Script-for-Windows, `Sophia_Script_for_Windows_11/Module/Sophia.psm1`) |
| WPKGS | microsoft/winget-pkgs, Stand Commit `18b222322b31` (07.12.2026), Verzeichnis `manifests/` |
| WCLI | microsoft/winget-cli, `doc/windows/package-manager/winget/returnCodes.md` |
| MS-WG | Microsoft Learn: „Use WinGet to install and manage applications“ und „install command“ |
| MS-PM | Microsoft Learn: `Windows.Management.Deployment.PackageManager` (`RemovePackageAsync`, `DeprovisionPackageForAllUsersAsync`, `RemovalOptions`) |
| MS-WUA | Microsoft Learn: `IUpdateSearcher::Search` (Suchsprache, Beispiel `IsInstalled = 0 and IsHidden = 0`) |
| MS-URI | Microsoft Learn: „Launch the Windows Settings app“ (Liste der `ms-settings:`-URIs) |

## 1. Einstellungen (Whitelist `setup::settings::DEFS`, nur HKCU, keine Adminrechte)

| ID | Ort (HKCU) | an / aus | Win | Stufe | Quelle |
|---|---|---|---|---|---|
| `privacy.advertising_id` | `Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo` `Enabled` | 1 / 0 | 10, 11 | B (undokumentiert) | W11D `Disable_Telemetry.reg`, WU `tweaks.json`, SOPH `AdvertisingID`. Microsoft dokumentiert nur den HKLM-Wert (MS-MC 18.1). Richtlinie (nur lesen): HKLM `Software\Policies\Microsoft\Windows\AdvertisingInfo` `DisabledByGroupPolicy`=1 (MS-CSP Privacy/DisableAdvertisingId) |
| `privacy.tailored` | `Software\Microsoft\Windows\CurrentVersion\Privacy` `TailoredExperiencesWithDiagnosticDataEnabled` | 1 / 0 | 10, 11 | B (undokumentiert) | W11D, WU, SOPH. Richtlinie (nur lesen): HKCU `Software\Policies\Microsoft\Windows\CloudContent` `DisableTailoredExperiencesWithDiagnosticData`=1 (MS-CSP Experience, MS-MC) |
| `privacy.inking` | `Software\Microsoft\Input\TIPC` `Enabled` | 1 / 0 | 10, 11 | B (undokumentiert) | W11D `Disable_Telemetry.reg`, WU `tweaks.json`. Richtlinie (nur lesen): HKLM `Software\Microsoft\Windows\CurrentVersion\Policies\TextInput` `AllowLinguisticDataCollection`=0 (MS-CSP TextInput) |
| `privacy.language_list` | `Control Panel\International\User Profile` `HttpAcceptLanguageOptOut` | 0 / 1 (Schalter „Websites dürfen Sprachliste abrufen“) | 10, 11 | A (Wert 1 = aus) | MS-MC 18.1; SOPH (`LanguageListAccess`). Wert 0 für „an“ ist nicht dokumentiert (SOPH löscht den Wert stattdessen) – das Zurücklesen prüft nur, ob 0 steht |
| `privacy.track_progs` | `Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced` `Start_TrackProgs` | 1 / 0 | 10, 11 | A (Wert 0 = aus) | MS-MC 18.1 („Let Windows track app launches to improve Start and search results“); W11D, WU |
| `explorer.file_ext` | `…\Explorer\Advanced` `HideFileExt` | 0 / 1 (Schalter „Dateiendungen anzeigen“) | 10, 11 | B (undokumentiert) | W11D `Show_Extensions_For_Known_File_Types.reg`, WU, SOPH `FileExtensions` |
| `explorer.hidden` | `…\Explorer\Advanced` `Hidden` | 1 / 2 | 10, 11 | B (undokumentiert) | W11D `Show_Hidden_Folders.reg` (1), SOPH `HiddenItems` (1 = anzeigen, 2 = ausblenden). WU nennt 0 als Ausgangswert – widerspricht SOPH; Sys-Conf schreibt nur 1 und 2, andere Werte gelten als „nicht lesbar“ und werden nie angefasst. `ShowSuperHidden` wird nie angefasst |
| `explorer.launch_this_pc` | `…\Explorer\Advanced` `LaunchTo` | 1 / 2 (Schalter „Explorer öffnet ‚Dieser PC‘“) | 10, 11 | B (undokumentiert) | W11D `Launch_File_Explorer_To_This_PC.reg` (1) / `…_To_Home.reg` (2), WU (1), SOPH `OpenFileExplorerTo` (1 = Dieser PC, 2 = Schnellzugriff) |
| `taskbar.align_left` | `…\Explorer\Advanced` `TaskbarAl` | 0 / 1 (Schalter „Taskleiste links“) | 11 | B (undokumentiert) | W11D `Align_Taskbar_Left.reg` (0), WU, SOPH `TaskbarAlignment` (0 = links, 1 = Mitte) |
| `taskbar.search` | `Software\Microsoft\Windows\CurrentVersion\Search` `SearchboxTaskbarMode` | Auswahl 0 / 1 / 2 | 11 | B (undokumentiert) | W11D `Hide_Search_Taskbar.reg` (0), `Show_Search_Box.reg` (2); WU (1); SOPH `TaskbarSearch` (0 = aus, 1 = Symbol, 2 = Suchfeld, 3 = Symbol + Beschriftung). Wert 3 wird nur angezeigt, nicht angeboten. Richtlinien (nur lesen): HKLM `Software\Policies\Microsoft\Windows\Windows Search` `SearchOnTaskbarMode` (MS-CSP Search/ConfigureSearchOnTaskbarMode, jeder Wert sperrt) und `DisableSearch`=1 |
| `taskbar.taskview` | `…\Explorer\Advanced` `ShowTaskViewButton` | 1 / 0 | 11 | B (undokumentiert) | W11D `Hide_Taskview_Taskbar.reg`, WU, SOPH `TaskViewButton`. Richtlinie (nur lesen): HKCU/HKLM `Software\Policies\Microsoft\Windows\Explorer` `HideTaskViewButton`=1 (MS-CSP Start) |
| `start.recommendations` | `…\Explorer\Advanced` `Start_IrisRecommendations` | 1 / 0 | 11 | B (undokumentiert) | SOPH (setzt 0 / löscht), winutil `tools/autounattend.xml` (0). Wirkung je nach Build ungeprüft – Zurücklesen prüft nur den Wert |

**Datenschutz, die Sys-Conf nicht setzt** (nur [Datenschutzeinstellungen öffnen] mit `ms-settings:privacy`, MS-URI):
optionale Diagnosedaten, „Mein Gerät suchen“ und alles, was HKLM braucht.

### Weggelassen (Einstellungen)

| Kandidat | Grund |
|---|---|
| Standortzugriff (`…\CapabilityAccessManager\ConsentStore\location` `Value`) | Stufe C: nur SOPH beschreibt den HKCU-Wert (REG_SZ „Allow“/„Deny“); Microsoft dokumentiert nur Richtlinien unter HKLM (MS-MC 18.2). Kein zweiter Beleg → weggelassen |
| Copilot-Knopf (`ShowCopilotButton`) | Stufe C: nur W11D; WU und SOPH kennen den Wert nicht. Ausserdem ist Copilot inzwischen eine eigene App |
| Widgets (`TaskbarDa`) | Windows schützt den Wert gegen fremde Programme: SOPH schreibt ihn nur über eine umbenannte Kopie von PowerShell. Nicht über einen normalen Registry-Zugriff setzbar → weggelassen (wie in Etappe 4) |
| Startmenü-Bereich „Empfohlen“ ganz ausblenden | Nur als Richtlinie (`HideRecommendedSection`, MS-CSP Start) – Richtlinien schreibt Sys-Conf nie |
| Standard-Apps, klassisches Kontextmenü, Tastaturlayout, Region, Hintergrundbild, Pins, Defender/Firewall/UAC/SmartScreen/Windows Update | Ausdrücklich nicht in dieser Etappe |

Wirksamkeit: Microsoft dokumentiert keine Änderungsmeldung, die Explorer- und Taskleisten-Werte sofort
übernimmt. Sys-Conf sendet darum **keine** Meldung und sagt im Sheet ehrlich „wirkt im nächsten
Explorer-Fenster oder nach erneuter Anmeldung“.

## 2. Apps entfernen (feste Liste `setup::appx::APPS`)

Paketnamen (`Package.Id.Name`, nie der Versionsstring). Stufe B, wenn MS-VDOT (von Microsoft verlinkt)
und W11D übereinstimmen; MS-PBR nennt zusätzlich die Kurz-ID der Microsoft-Richtlinie (ohne Paketnamen).

| ID | Anzeige | Paketname(n) | Win | Stufe | Quelle |
|---|---|---|---|---|---|
| `solitaire` | Microsoft Solitaire Collection | `Microsoft.MicrosoftSolitaireCollection` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `MicrosoftSolitaireCollection` |
| `xbox` | Xbox-App | `Microsoft.GamingApp`, `Microsoft.XboxApp` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `GamingApp` |
| `xbox_gamebar` | Xbox Game Bar | `Microsoft.XboxGamingOverlay`, `Microsoft.XboxGameOverlay` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `XboxGamingOverlay` |
| `clipchamp` | Clipchamp | `Clipchamp.Clipchamp` | 11 | B | MS-VDOT, W11D, MS-PBR `Clipchamp` |
| `teams_personal` | Microsoft Teams (privat) | `MicrosoftTeams` | 11 | B | MS-VDOT, W11D |
| `copilot` | Microsoft Copilot | `Microsoft.Copilot` | 11 | B | MS-VDOT, W11D (`DisableCopilot`), MS-PBR `Copilot` |
| `bing_news` | Microsoft News | `Microsoft.BingNews` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `BingNews` |
| `bing_weather` | Microsoft Wetter | `Microsoft.BingWeather` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `BingWeather` |
| `tips` | Tipps (Erste Schritte) | `Microsoft.Getstarted` | 10, 11 | B | MS-VDOT, W11D |
| `office_hub` | Microsoft 365 (Office) | `Microsoft.MicrosoftOfficeHub` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `MicrosoftOfficeHub` |
| `feedback_hub` | Feedback-Hub | `Microsoft.WindowsFeedbackHub` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `WindowsFeedbackHub` |
| `phone_link` | Smartphone-Link | `Microsoft.YourPhone` | 10, 11 | B | MS-VDOT, W11D |
| `todo` | Microsoft To Do | `Microsoft.Todos` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `Todo` |
| `power_automate` | Power Automate | `Microsoft.PowerAutomateDesktop` | 11 | B | MS-VDOT, W11D |
| `quick_assist` | Remotehilfe (Quick Assist) | `MicrosoftCorporationII.QuickAssist` | 10, 11 | B | MS-VDOT, W11D, MS-PBR `QuickAssist` |
| `mixed_reality` | Mixed Reality-Portal | `Microsoft.MixedReality.Portal` | 10 | B | MS-VDOT, W11D |
| `viewer_3d` | 3D-Viewer | `Microsoft.Microsoft3DViewer` | 10 | B | MS-VDOT, W11D |
| `maps` | Karten | `Microsoft.WindowsMaps` | 10, 11 | B | MS-VDOT, W11D |
| `movies_tv` | Filme & TV | `Microsoft.ZuneVideo` | 10, 11 | B | MS-VDOT, W11D |
| `skype` | Skype | `Microsoft.SkypeApp` | 10 | B | MS-VDOT, W11D |
| `cortana` | Cortana (App) | `Microsoft.549981C3F5F10` | 10 | B | MS-VDOT („Cortana“), W11D |

**Negativliste** (`setup::appx::NEVER`, hartcodiert, wird bei jedem Entfernen geprüft): Microsoft Store
(`Microsoft.WindowsStore`, `Microsoft.StorePurchaseApp`), App Installer (`Microsoft.DesktopAppInstaller`,
`Microsoft.Winget.*`), Windows-Sicherheit (`Microsoft.SecHealthUI`, `Microsoft.Windows.SecHealthUI`),
Shell (`Microsoft.Windows.ShellExperienceHost`, `Microsoft.Windows.StartMenuExperienceHost`,
`MicrosoftWindows.Client.*`, `Microsoft.Windows.Search`, `Microsoft.Windows.Cortana` = Suche unter Windows 10),
Windows Terminal (`Microsoft.WindowsTerminal`), Einstellungen (`windows.immersivecontrolpanel`),
Edge und WebView2 (`Microsoft.MicrosoftEdge*`, `Microsoft.Edge*`, `Microsoft.WebView2*`), alle
`Microsoft.VCLibs.*`, `Microsoft.NET.*`, `Microsoft.UI.Xaml.*`, `Microsoft.WindowsAppRuntime.*`,
`Microsoft.Services.Store.Engagement`, sowie jedes Paket mit `IsFramework` oder `SignatureKind = System`.

### Technik (MS-PM)

* Installierte Pakete: `PackageManager.FindPackagesForUser("")` (aktueller Benutzer).
* Entfernen „nur für mein Konto“: `RemovePackageAsync(fullName)`.
* „Für alle Konten“: `RemovePackageAsync(fullName, RemovalOptions.RemoveForAllUsers)` – **RemovalOptions.RemoveForAllUsers
  = 524288, laut Doku erst ab Windows 10, Version 2004 (19041)** (nicht 1809, wie im Auftrag vermutet), danach
  `DeprovisionPackageForAllUsersAsync(familyName)` – Windows 10 1809 (17763); „The caller of this method must have
  administrator privilege.“
* Wiederbereitstellung durch grosse Updates: MS-PBR nennt „User sign-in after an OS upgrade“ als Zeitpunkt, an dem die
  Richtlinie erneut entfernt; die Learn-VDI-Seite verlinkt „Keeping apps from coming back when deploying the feature
  update“. Formulierung im Sheet darum vorsichtig: „Grosse Windows-Updates (Funktionsupdates) können einzelne Apps
  wieder bereitstellen.“

### Weggelassen (Apps)

| Kandidat | Grund |
|---|---|
| Microsoft Teams (neu, `MSTeams`) | Das neue Teams ist dieselbe App für Arbeit und privat – auf Firmen-Laptops wäre das die Arbeits-App. Nur das alte private Teams (`MicrosoftTeams`) steht in der Liste |
| Hilfe anfordern (`Microsoft.GetHelp`) | W11D stuft das Entfernen als „unsafe“ ein; ob Windows-Problembehandlungen davon abhängen, ist nicht belegt → lieber nicht |
| Groove-Musik (`Microsoft.ZuneMusic`) | Unter Windows 11 heisst dieses Paket „Medienwiedergabe“ (MS-PBR `MediaPlayer`) – Verwechslungsgefahr |
| Microsoft Family (`MicrosoftCorporationII.MicrosoftFamily`) | Stufe C: nur W11D |
| Spotify, Disney+, TikTok, Instagram, Facebook, Candy Crush | Stufe C: Paketnamen nur in W11D, keine zweite Quelle |
| Xbox Identity Provider, Xbox TCUI, Xbox Sprachausgabe | W11D: „unsafe“ (Anmeldung in Spielen); nicht nötig |
| Hersteller-Software, OneDrive, Edge, Defender | Ausdrücklich nicht in dieser Etappe |

## 3. Programme (kuratierte Liste `setup::winget::CURATED`)

Alle IDs im Repository WPKGS gefunden; `PackageIdentifier` aus einem echten Manifest gelesen.

| ID | Name | Hersteller (laut Manifest) | Repository-Pfad |
|---|---|---|---|
| `7zip.7zip` | 7-Zip | Igor Pavlov | `manifests/7/7zip/7zip` |
| `VideoLAN.VLC` | VLC media player | VideoLAN | `manifests/v/VideoLAN/VLC` |
| `Mozilla.Thunderbird` | Mozilla Thunderbird | Mozilla | `manifests/m/Mozilla/Thunderbird` |
| `Notepad++.Notepad++` | Notepad++ | Notepad++ Team | `manifests/n/Notepad++/Notepad++` |
| `Adobe.Acrobat.Reader.64-bit` | Adobe Acrobat Reader (64-bit) | Adobe | `manifests/a/Adobe/Acrobat/Reader/64-bit` |
| `TheDocumentFoundation.LibreOffice` | LibreOffice | The Document Foundation | `manifests/t/TheDocumentFoundation/LibreOffice` |
| `Microsoft.PowerToys` | PowerToys | Microsoft Corporation | `manifests/m/Microsoft/PowerToys` |
| `Microsoft.WindowsTerminal` | Windows Terminal | Microsoft Corporation | `manifests/m/Microsoft/WindowsTerminal` |
| `WinDirStat.WinDirStat` | WinDirStat | The WinDirStat Team | `manifests/w/WinDirStat/WinDirStat` |
| `REALiX.HWiNFO` | HWiNFO | Martin Malik, REALiX s.r.o. | `manifests/r/REALiX/HWiNFO` |
| `AntibodySoftware.WizTree` | WizTree | Antibody Software | `manifests/a/AntibodySoftware/WizTree` (geprüft 08.12.2026, Version 4.34, Lizenz „Proprietary“) |
| `voidtools.Everything` | Everything | voidtools | `manifests/v/voidtools/Everything` (geprüft 08.12.2026, Version 1.4.1.1032, Lizenz MIT) |
| `Apple.iTunes` | iTunes | Apple Inc. | `manifests/a/Apple/iTunes` (geprüft 08.12.2026, Version 12.13.12.3, Lizenz „Proprietary“) |

### Browser (Etappe 7, Gruppe „Browser“ oben in der Liste)

Alle sieben Manifeste am **16.12.2026** im Repository WPKGS gelesen (Stand `master` vom 16.12.2026, Commit `e86342b`).
Scope = was winget ohne Vorgabe wählt: Laut winget-cli `doc/Settings.md` („Preferences and Requirements“) ist der
Standard „für den aktuellen Benutzer“, wenn das Manifest einen solchen Installer hat, sonst „für alle“.

| ID | Name | Hersteller (laut Manifest) | Repository-Pfad, Version | Installer, Scope | Herstellerseite (`links.rs`) |
|---|---|---|---|---|---|
| `Google.Chrome` | Google Chrome | Google LLC | `manifests/g/Google/Chrome`, 159.0.8154.59 | wix (MSI), `machine`, `ElevationRequirement: elevatesSelf` | `vendor-chrome` → https://www.google.com/chrome/ |
| `Mozilla.Firefox.de` | Mozilla Firefox (de) | Mozilla | `manifests/m/Mozilla/Firefox/de`, 162.0 (Installer `…/win64/de/…`) | nullsoft, `machine` | `vendor-firefox` → https://www.firefox.com/de/ |
| `MullvadVPN.MullvadBrowser` | Mullvad Browser | Mullvad VPN | `manifests/m/MullvadVPN/MullvadBrowser`, 16.0.4 | nullsoft, nur `user` | `vendor-mullvad` → https://mullvad.net/de/browser |
| `ImputNet.Helium` | Helium | The Helium Authors | `manifests/i/ImputNet/Helium`, 0.23.1.1 | nullsoft, `user` und `machine` → `user` | `vendor-helium` → https://helium.computer/ |
| `Vivaldi.Vivaldi` | Vivaldi | Vivaldi Technologies AS. | `manifests/v/Vivaldi/Vivaldi`, 8.3.4191.57 | exe, `user` und `machine` → `user` | `vendor-vivaldi` → https://vivaldi.com/de/ |
| `Brave.Brave` | Brave | Brave Software Inc | `manifests/b/Brave/Brave`, 159.1.101.63 | exe, `user` (Silent-Setup) und `machine` (`elevationRequired`) → `user` | `vendor-brave` → https://brave.com/de/ |
| `DuckDuckGo.DesktopBrowser` | DuckDuckGo | DuckDuckGo | `manifests/d/DuckDuckGo/DesktopBrowser`, 0.184.3.0 | msix (Paket pro Benutzer) | `vendor-duckduckgo` → https://duckduckgo.com/windows |

* **Firefox:** `Mozilla.Firefox` installiert laut Manifest die englische Ausgabe (`PackageName: Mozilla Firefox (en-US)`,
  Installer `…/win64/en-US/…`). Neu `Mozilla.Firefox.de`. Alte Presets mit `Mozilla.Firefox` werden über
  `winget::ALIASES` auf `Mozilla.Firefox.de` umgelenkt (Test `altes_firefox_preset_installiert_deutsch`).
* **Herstellerseiten** am 16.12.2026 aufgerufen (Status 200). `https://www.mozilla.org/de/firefox/` leitet auf
  `https://www.firefox.com/de/` weiter – eingetragen ist das Ziel. `duckduckgo.com/windows` zeigt „Download the
  DuckDuckGo Browser for Windows“.
* **„Nur dieses Konto“:** Mullvad, Helium, Vivaldi, Brave und DuckDuckGo landen im Konto, unter dem winget läuft. Läuft
  Sys-Conf mit dem Passwort eines anderen Administrators, ist das jenes Konto – Sys-Conf erkennt das
  (`system::accounts`: `GetUserNameExW` gegen `WTSQuerySessionInformationW`) und sagt es im Sheet und über der Liste.

#### Chrome: warum es scheitern kann (Etappe 7, 1c)

* **Prüfsumme (belegt):** Das Manifest nennt die feste Adresse
  `https://dl.google.com/dl/chrome/install/googlechromestandaloneenterprise64.msi` und einen festen `InstallerSha256`.
  Unter dieser Adresse liefert Google immer die neuste Version. Erscheint eine neue Version, bevor das Manifest
  nachgeführt ist (am 16.12.2026 stand es noch auf 159.0.8154.59, ReleaseDate 08.12.2026), passt der Hash nicht:
  winget bricht mit `0x8A150011` (APPINSTALLER_CLI_ERROR_INSTALLER_HASH_MISMATCH, WCLI `returnCodes.md`) ab.
  Sys-Conf nimmt dafür nie `--ignore-security-hash` oder `--force` (Verbotsliste).
* **Rechte (wahrscheinlich, ungeprüft):** Der Installer ist eine MSI für alle Konten mit `elevatesSelf`. winget
  erhöht dafür nicht selbst (WCLI `ShellExecuteInstallerHandler.cpp`: `runas` nur bei `elevationRequired`), sondern
  verlässt sich auf den Installer. Mit `--silent` läuft die MSI ohne Oberfläche; ob Windows Installer dann ohne
  Adminrechte noch eine UAC-Abfrage zeigt oder abbricht, ist hier nicht prüfbar. Bricht der Installer mit einem
  Fehlercode ab, meldet winget `0x8A150006` (WCLI `InstallFlow.cpp`, „ShellExecute install failed“) – das war bisher
  nicht übersetzt und erscheint jetzt als „Der Installer des Herstellers hat mit einem Fehler aufgehört … ohne
  Adminrechte scheitern …“. **Test auf dem Yoga 7: Chrome einmal ohne und einmal mit Adminrechten.**
* **Argumente:** unverändert (`install --id Google.Chrome --exact --source winget --silent --disable-interactivity`
  + Zustimmung). Exit-Code-Übersetzung geprüft: `0x8A150011` → neuer Text, `0x8A150006` neu.

Weggelassen: keine (alle 20 belegt). WizTree, Everything und iTunes stehen nicht im mitgelieferten Preset.

**Hinweise in der Zeile und im Anwenden-Sheet** (`winget::Program::note`):

* WizTree – EULA `diskanalyzer.com/eula` (gelesen 08.12.2026): „WizTree is free for PERSONAL USE ONLY.“ und
  „Use of WizTree in a commercial environment requires the purchase of a 'supporter code' for each business site
  (physical location).“ Ab 100 Mitarbeitenden pro Standort eine „Enterprise License“. → Text: „Nur privat gratis. In
  Firmen braucht es eine Lizenz (Supporter-Code) pro Standort.“
* iTunes – Apple-Support `support.apple.com/118290` („Download Apple Music, Apple TV, Apple Devices, and iTunes for
  Windows“, gelesen 08.12.2026): Apple empfiehlt die drei Apps Apple Music, Apple TV und Apple-Geräte aus dem Microsoft
  Store; „On your Windows PC, you manage your podcasts and audiobooks in iTunes.“ Ältere PCs nennt die Seite **nicht** –
  darum steht im Hinweis nur „iTunes für Podcasts und Hörbücher“.

### winget-Aufruf (MS-WG, WCLI)

* Pfad: `%LOCALAPPDATA%\Microsoft\WindowsApps\winget.exe` (vollständig, keine PATH-Suche).
* Argumente: `install --id <ID> --exact --source winget --silent --disable-interactivity`, mit Häkchen zusätzlich
  `--accept-package-agreements --accept-source-agreements` (MS-WG: „applies to the package's own license terms only —
  it does not affect optional components or bundled software“).
* MS-WG: „WinGet will not be available until you have logged into Windows as a user for the first time“, Windows Sandbox
  enthält kein WinGet. App Installer im Store: `https://apps.microsoft.com/detail/9nblggh4nns1` (Link auf der Learn-Seite).
* Rückgabecodes (WCLI): `0x8A150014` keine Pakete gefunden, `0x8A15002B` keine passende Aktualisierung,
  `0x8A150046` Quellvereinbarung nicht akzeptiert, `0x8A150041` Paketvereinbarung nicht akzeptiert,
  `0x8A150107` kein Internet, `0x8A150109` Neustart nötig zum Abschluss, `0x8A15010B` Installer startet neu,
  `0x8A15010C` abgebrochen, `0x8A15010D` andere Version schon installiert, `0x8A15010E` höhere Version schon installiert,
  `0x8A15010F` / `0x8A15003A` durch Richtlinie blockiert, `0x8A150061` schon installiert, `0x8A150101`/`0x8A150103`
  Programm/Datei in Gebrauch, `0x8A150102` andere Installation läuft, `0x8A150105` Datenträger voll,
  `0x8A150008` Download fehlgeschlagen, `0x8A150011` Prüfsumme falsch, `0x8A150010` kein passender Installer,
  `0x8A150056` Installer verweigert Adminrechte.

### Von Hand installieren (Etappe 6) – Sys-Conf installiert hier nichts

Feste Link-Liste `links::LINKS` (Regel 21): Das Frontend schickt nur die ID, die Adresse steht im Backend. Nie aus
Presets oder Eingaben. Keine Store-Quelle über winget (`--source msstore`), kein Download, kein Installer.

| Link-ID | Adresse | Quelle / Prüfung |
|---|---|---|
| `sophos-central` | `https://central.sophos.com` | Login-Seite von Sophos Central (geprüft 08.12.2026) |
| `starface-app` | `https://starface.com/produktwelt/desktop-mobile-app/` | Produktseite „STARFACE Desktop & Mobile App mit integriertem Softphone“ |
| `starface-versions` | `https://knowledge.starface.de/pages/viewpage.action?pageId=46564694` | Offizielle „Übersicht der STARFACE Downloads“ (STARFACE WIKI), nennt je Version die nötige Server-Version |
| `pcmanager-store` | `ms-windows-store://pdp/?ProductId=9PM860492SZD` | URI-Form laut Microsoft Learn „Using ms-windows-store URIs in Windows apps“ („recommended way to link to a specific product“); `apps.microsoft.com/detail/9pm860492szd` heisst „Microsoft PC Manager“ |

* Sophos Connect: kein Knopf (gibt es im VPN-Portal der jeweiligen Firewall).
* STARFACE: Dass die Hauptversion der App zur Telefonanlage passen muss, steht auf der Produktseite **nicht wörtlich**;
  die Download-Übersicht nennt je App-Version eine Voraussetzung an die Server-Version (Angabe aus dem Auftrag).
* PC Manager: regionale Verfügbarkeit steht auf `pcmanager.microsoft.com` nicht – der Text sagt darum nur, dass der
  Store sie nicht überall anbietet.
* Öffnen ohne Adminrechte: Läuft Sys-Conf erhöht, öffnet der Explorer die Adresse (Raymond Chen, „How can I launch an
  unelevated process from my elevated process and vice versa?“, The Old New Thing, 18.11.2013: Desktop-Ansicht →
  `IShellFolderViewDual::Application` → `IShellDispatch2::ShellExecute`). Klappt das nicht, öffnet Sys-Conf nichts und
  zeigt die Adresse mit „Kopieren“.

## 4. Updates (MS-WUA, MS-URI)

* Suche: `IUpdateSession::CreateUpdateSearcher` → `BeginSearch("IsInstalled=0 and IsHidden=0")` → `EndSearch`;
  Abbrechen über `ISearchJob::RequestAbort`. Kriterium wörtlich aus dem Beispiel der Learn-Seite.
* Kein Download, keine Installation.
* Öffnen: `ms-settings:windowsupdate`, `ms-settings:windowsupdate-history` (MS-URI).
  `ms-settings:windowsupdate-action` steht in der Liste, ohne Beschreibung; Berichte sagen, dass es unter Windows 11
  keine Suche mehr anstösst → **nicht verwendet**.
* Ausstehender Neustart: dieselbe Erkennung wie Etappe 3 (`CBS\RebootPending`, `WindowsUpdate\Auto Update\RebootRequired`).

## 5. Öffnen-Ziele (neu in `checks/open.rs`)

| ID | Ziel | Quelle |
|---|---|---|
| `privacy` | `ms-settings:privacy` | MS-URI |
| `windowsupdate` | `ms-settings:windowsupdate` | MS-URI |
| `updatehistory` | `ms-settings:windowsupdate-history` | MS-URI |
| `language` | `ms-settings:regionlanguage` | MS-URI („Language“) |
| `appinstaller` | `https://apps.microsoft.com/detail/9nblggh4nns1` | Link auf MS-WG |
