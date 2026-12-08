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
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx.send(buf);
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
    // Auch das Lesen hat ein Zeitlimit: Hält ein Unterprozess die Pipe offen, würde read_to_end
    // sonst ewig warten (Etappe 6: „wird geprüft …“ muss immer enden).
    let bytes = wait_output(&rx, deadline.max(Instant::now() + OUTPUT_GRACE))?;
    Ok(crate::runner::decode_console_bytes(&bytes))
}

/// Nach dem Prozessende höchstens so lange auf den Rest der Ausgabe warten.
#[allow(dead_code)]
const OUTPUT_GRACE: Duration = Duration::from_secs(2);

/// Ausgabe des Lese-Threads abholen – spätestens bis `deadline`, dann Fehler statt Hängen.
#[allow(dead_code)]
fn wait_output(rx: &std::sync::mpsc::Receiver<Vec<u8>>, deadline: Instant) -> Result<Vec<u8>, String> {
    let left = deadline.saturating_duration_since(Instant::now());
    rx.recv_timeout(left).map_err(|_| "Zeitüberschreitung beim Lesen der Ausgabe.".to_string())
}

#[cfg(not(windows))]
pub fn run_fixed(_script: &'static str, _timeout: Duration) -> Result<String, String> {
    let _ = Instant::now();
    Err("PowerShell gibt es nur unter Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ausgabe_kommt_rechtzeitig() {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(b"0|Healthy".to_vec()).unwrap();
        assert_eq!(wait_output(&rx, Instant::now() + Duration::from_secs(1)).unwrap(), b"0|Healthy");
    }

    #[test]
    fn haengende_ausgabe_endet_mit_zeitlimit() {
        // Sender lebt weiter, schickt aber nie etwas (Pipe bleibt offen) → Fehler nach dem Limit
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let start = Instant::now();
        let r = wait_output(&rx, Instant::now() + Duration::from_millis(80));
        assert!(r.is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
        drop(tx);
    }

    #[test]
    fn abgelaufene_frist_wartet_nicht() {
        let (_tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        assert!(wait_output(&rx, Instant::now() - Duration::from_millis(1)).is_err());
    }
}
