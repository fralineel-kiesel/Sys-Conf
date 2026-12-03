# PawnIO-Module (eingebettet)

Diese zwei Dateien bettet Sys-Conf **unverändert** in die exe ein (`include_bytes!` in
`src/cpu_temp.rs`). Es sind signierte PawnIO-Module – der PawnIO-Treiber prüft die Signatur
selbst beim Laden. Sie werden nur benutzt, wenn PawnIO installiert ist (Installation nur auf
ausdrücklichen Klick, siehe `src/pawnio.rs`).

| Datei | Grösse | SHA-256 | genutzte Funktion |
|---|---|---|---|
| `IntelMSR.bin` | 5 452 Byte | `30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12` | `ioctl_read_msr` (nur 0x1A2, 0x1B1, 0x19C) |
| `AMDFamily17.bin` | 10 652 Byte | `dae74615761b78bdf064dfb3e136252ddcc6fc727d88f14738d0e5800d427a91` | `ioctl_read_smn` (nur 0x00059800) |

- **Quelle:** https://github.com/namazso/PawnIO.Modules, Release `0.2.12`,
  Asset `release_0_2_12.zip` (SHA-256 `09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d`).
- **Quelltext** der Module (`IntelMSR.p`, `AMDFamily17.p`) liegt im selben Repository.
- **Lizenz:** GNU LGPL 2.1 – siehe `COPYING` (aus dem Release-Archiv) und `THIRD-PARTY-NOTICES.md`.

Aktualisieren: neues Release herunterladen, Dateien ersetzen, Prüfsummen hier und im Test
`cpu_temp::tests::eingebettete_module_unveraendert` anpassen.
