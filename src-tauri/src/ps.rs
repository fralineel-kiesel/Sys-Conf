//! PowerShell als letzter Ausweg (Regel aus CLAUDE.md), z. B. für den Gesundheitsstatus
//! der Laufwerke, den es nur über die Storage-Management-API (CIM) gibt.
//!
//! * Nur **feste** Skripttexte (`&'static str`) – nie etwas aus Benutzereingaben.
//! * `-NoProfile -NonInteractive`, kein Fenster (`CREATE_NO_WINDOW`).
//! * Zeitlimit: danach wird der Prozess beendet.
//! * Nur auf Anforderung (beim Öffnen des Reiters), nie im Hintergrund.

use std::time::{Duration, Instant};

/// Festes Skript mit Zeitlimit ausführen, Standardausgabe zurückgeben.
#[cfg(windows)]
pub fn run_fixed(script: &'static str, timeout: Duration) -> Result<String, String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let exe = format!(r"{root}\System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(exe)
        .args(["-NoProfile", "-NonInteractive", "-NoLogo", "-Command", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("PowerShell konnte nicht gestartet werden: {e}"))?;
    // Ausgabe in einem eigenen Thread lesen, damit eine volle Pipe nichts blockiert
    let mut stdout = child.stdout.take().ok_or("Keine Ausgabe von PowerShell.")?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Zeitüberschreitung bei der Abfrage.".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(format!("PowerShell: {e}")),
        }
    }
    let bytes = reader.join().unwrap_or_default();
    Ok(crate::runner::decode_console_bytes(&bytes))
}

#[cfg(not(windows))]
pub fn run_fixed(_script: &'static str, _timeout: Duration) -> Result<String, String> {
    let _ = Instant::now();
    Err("PowerShell gibt es nur unter Windows.".into())
}
