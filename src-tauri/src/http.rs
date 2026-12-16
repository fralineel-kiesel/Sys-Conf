//! Gemeinsamer HTTPS-Abruf über WinHTTP (kein HTTP-/TLS-Crate) – für genau zwei Stellen:
//! den PawnIO-Installer (`pawnio.rs`, Etappe 2) und das Update von Sys-Conf (`update.rs`, Etappe 7).
//!
//! Regeln (gelten für jeden Aufruf):
//! * Nur `https://`, nur Port 443, keine Anmeldedaten in der Adresse.
//! * Nur Hosts aus der Liste, die der Aufrufer mitgibt (`Policy::hosts`) – auch nach Weiterleitungen.
//! * Weiterleitungen folgt WinHTTP NIE selbst; jede wird hier geprüft (höchstens `MAX_REDIRECTS`).
//! * Grössenlimit (`Policy::max_bytes`), Zeitlimits für Verbindung und Übertragung, Abbrechen per Flag.
//! * Nur TLS 1.2/1.3.
//!
//! Die Adress-Prüfung ist rein und getestet; der Abruf selbst ist eine dünne Windows-Schicht.

use std::sync::atomic::AtomicBool;

/// Höchstens so viele Weiterleitungen (GitHub: Release → Speicher-Host = 1).
pub const MAX_REDIRECTS: usize = 5;
pub const CONNECT_TIMEOUT_MS: i32 = 15_000;
pub const TRANSFER_TIMEOUT_MS: i32 = 30_000;

/// Eine geprüfte https-Adresse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpsUrl {
    pub host: String,
    /// Pfad inkl. Query, beginnt mit „/“
    pub path: String,
}

/// Was ein Abruf darf.
pub struct Policy<'a> {
    /// erlaubte Hosts (klein geschrieben)
    pub hosts: &'a [&'a str],
    /// grösste erlaubte Antwort in Bytes
    pub max_bytes: u64,
    /// gesetzt = sofort abbrechen
    pub cancel: &'a AtomicBool,
    /// optionaler Accept-Header (GitHub-API)
    pub accept: Option<&'a str>,
}

/// Fehler eines Abrufs: `status` ist gesetzt, wenn der Server mit einem Status ≠ 200 antwortet
/// (z. B. 404 = noch kein Release).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpError {
    pub status: Option<u32>,
    pub message: String,
}

impl HttpError {
    pub fn msg(m: impl Into<String>) -> HttpError {
        HttpError { status: None, message: m.into() }
    }
}

impl From<String> for HttpError {
    fn from(m: String) -> Self {
        HttpError::msg(m)
    }
}

/// Text für zu grosse Dateien (Download bricht ab).
pub const TOO_BIG: &str = "Die Datei ist grösser als erwartet – abgebrochen.";
pub const CANCELLED: &str = "Abgebrochen.";

/// Nur `https://<erlaubter Host>[:443]/…` – kein http, keine Anmeldedaten, kein anderer Port.
pub fn parse_https(url: &str, hosts: &[&str]) -> Result<HttpsUrl, String> {
    let url = url.trim();
    if url.len() > 4096 || url.chars().any(|c| c.is_control() || c == ' ' || c == '\\') {
        return Err("Ungültige Adresse.".into());
    }
    let rest = url
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &url[8..])
        .ok_or("Nur https-Adressen sind erlaubt.")?;
    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.contains('@') {
        return Err("Adressen mit Anmeldedaten sind nicht erlaubt.".into());
    }
    let host = match authority.rsplit_once(':') {
        Some((h, "443")) => h,
        Some(_) => return Err("Nur der Standard-Port 443 ist erlaubt.".into()),
        None => authority,
    }
    .to_ascii_lowercase();
    if !hosts.contains(&host.as_str()) {
        return Err(format!("Der Server „{host}“ ist nicht erlaubt."));
    }
    // Fragment (#…) wird nie gesendet
    let path = path.split('#').next().unwrap_or("/");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Ok(HttpsUrl { host, path })
}

/// Ziel einer Weiterleitung (Location-Header) prüfen. Relative Angaben („/pfad“) gelten
/// für denselben Host; alles andere muss wieder eine erlaubte https-Adresse sein.
pub fn redirect_target(current: &HttpsUrl, location: &str, hosts: &[&str]) -> Result<HttpsUrl, String> {
    let loc = location.trim();
    if loc.starts_with('/') && !loc.starts_with("//") {
        return parse_https(&format!("https://{}{}", current.host, loc), hosts);
    }
    parse_https(loc, hosts).map_err(|e| format!("Weiterleitung abgelehnt: {e}"))
}

#[cfg(windows)]
pub use imp::get;

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::winutil::{from_wide, wide};
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Networking::WinHttp::*;

    /// WinHTTP-Handle, schliesst sich selbst.
    struct HInternet(*mut c_void);
    impl HInternet {
        fn new(h: *mut c_void, what: &str) -> Result<HInternet, String> {
            if h.is_null() {
                // SAFETY: GetLastError direkt nach dem Aufruf.
                Err(format!("{what} gescheitert (Fehler {}).", unsafe { GetLastError() }))
            } else {
                Ok(HInternet(h))
            }
        }
    }
    impl Drop for HInternet {
        fn drop(&mut self) {
            // SAFETY: Handle stammt von WinHTTP und wird genau einmal geschlossen.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn net_error(code: u32) -> String {
        match code {
            12002 => "Zeitüberschreitung beim Herunterladen.".into(),
            12007 => "Der Server wurde nicht gefunden (keine Internetverbindung?).".into(),
            12029 | 12030 => "Keine Verbindung zum Server.".into(),
            12175 | 12045 | 12044 | 12057 => "Die sichere Verbindung (TLS) konnte nicht aufgebaut werden.".into(),
            _ => format!("Herunterladen gescheitert (Fehler {code})."),
        }
    }

    fn last_error() -> u32 {
        // SAFETY: liest nur den Fehlercode des Threads.
        unsafe { GetLastError() }
    }

    fn header_u64(req: &HInternet, info: u32) -> Option<u64> {
        // Als Text lesen: Content-Length kann über 4 GB sein (FLAG_NUMBER liefert nur 32 Bit)
        header_string(req, info).and_then(|s| s.trim().parse().ok())
    }

    fn header_string(req: &HInternet, info: u32) -> Option<String> {
        let mut buf = vec![0u16; 2048];
        let mut len = (buf.len() * 2) as u32;
        // SAFETY: Puffergrösse in Bytes; WinHTTP schreibt höchstens so viel.
        let ok = unsafe { WinHttpQueryHeaders(req.0, info, std::ptr::null(), buf.as_mut_ptr() as *mut c_void, &mut len, std::ptr::null_mut()) };
        (ok != 0).then(|| from_wide(&buf[..(len as usize / 2).min(buf.len())]))
    }

    /// GET mit den Regeln aus `policy`. Die Daten gehen stückweise an `sink`
    /// (Speicher oder Datei); `progress(geladen, gesamt)` nach jedem Stück.
    pub fn get(url: &str, policy: &Policy, sink: &mut dyn FnMut(&[u8]) -> Result<(), String>, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<(), HttpError> {
        let mut target = parse_https(url, policy.hosts)?;
        let agent = wide(&format!("Sys-Conf/{}", env!("CARGO_PKG_VERSION")));
        // SAFETY: Agent-String nullterminiert; Proxy automatisch wie im System eingestellt.
        let session = HInternet::new(
            unsafe { WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0) },
            "WinHTTP",
        )?;
        // SAFETY: gültiger Session-Handle.
        unsafe {
            WinHttpSetTimeouts(session.0, CONNECT_TIMEOUT_MS, CONNECT_TIMEOUT_MS, TRANSFER_TIMEOUT_MS, TRANSFER_TIMEOUT_MS);
            // Nur TLS 1.2/1.3 (1.3 fehlt auf alten Windows-10-Builds → dann nur 1.2)
            let both = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
            if WinHttpSetOption(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, &both as *const u32 as *const c_void, 4) == 0 {
                let only12 = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
                WinHttpSetOption(session.0, WINHTTP_OPTION_SECURE_PROTOCOLS, &only12 as *const u32 as *const c_void, 4);
            }
        }
        for _ in 0..=MAX_REDIRECTS {
            if policy.cancel.load(Ordering::SeqCst) {
                return Err(HttpError::msg(CANCELLED));
            }
            let host = wide(&target.host);
            // SAFETY: Session gültig, Host nullterminiert.
            let connect = HInternet::new(unsafe { WinHttpConnect(session.0, host.as_ptr(), 443, 0) }, "Verbindung")?;
            let verb = wide("GET");
            let path = wide(&target.path);
            // SAFETY: Strings nullterminiert; nur https (WINHTTP_FLAG_SECURE).
            let req = HInternet::new(
                unsafe { WinHttpOpenRequest(connect.0, verb.as_ptr(), path.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), WINHTTP_FLAG_SECURE) },
                "Anfrage",
            )?;
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            // SAFETY: Weiterleitungen nie automatisch – jede wird unten selbst geprüft.
            unsafe { WinHttpSetOption(req.0, WINHTTP_OPTION_REDIRECT_POLICY, &never as *const u32 as *const c_void, 4) };
            if let Some(accept) = policy.accept {
                let hdr = wide(&format!("Accept: {accept}"));
                // SAFETY: nullterminierter Header, Länge -1 = bis zur Null.
                unsafe { WinHttpAddRequestHeaders(req.0, hdr.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD) };
            }
            // SAFETY: Anfrage ohne Körper.
            if unsafe { WinHttpSendRequest(req.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) } == 0 || unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) } == 0 {
                return Err(HttpError::msg(net_error(last_error())));
            }
            let status = header_string(&req, WINHTTP_QUERY_STATUS_CODE).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let loc = header_string(&req, WINHTTP_QUERY_LOCATION).ok_or("Weiterleitung ohne Ziel.".to_string())?;
                target = redirect_target(&target, &loc, policy.hosts)?;
                continue;
            }
            if status != 200 {
                return Err(HttpError { status: Some(status), message: format!("Der Server antwortet mit Status {status}.") });
            }
            let total = header_u64(&req, WINHTTP_QUERY_CONTENT_LENGTH);
            if total.is_some_and(|t| t > policy.max_bytes) {
                return Err(HttpError::msg(TOO_BIG));
            }
            let mut done = 0u64;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                if policy.cancel.load(Ordering::SeqCst) {
                    return Err(HttpError::msg(CANCELLED));
                }
                let mut got = 0u32;
                // SAFETY: Puffer mit angegebener Länge.
                if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut got) } == 0 {
                    return Err(HttpError::msg(net_error(last_error())));
                }
                if got == 0 {
                    break;
                }
                done += u64::from(got);
                if done > policy.max_bytes {
                    return Err(HttpError::msg(TOO_BIG));
                }
                sink(&buf[..got as usize])?;
                progress(done, total);
            }
            return Ok(());
        }
        Err(HttpError::msg("Zu viele Weiterleitungen."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSTS: &[&str] = &["github.com", "objects.githubusercontent.com"];

    #[test]
    fn adressen() {
        assert_eq!(parse_https("https://github.com/a/b", HOSTS).unwrap(), HttpsUrl { host: "github.com".into(), path: "/a/b".into() });
        assert_eq!(parse_https("HTTPS://GitHub.com:443/x?y=1#frag", HOSTS).unwrap().path, "/x?y=1");
        for bad in [
            "http://github.com/a",
            "https://evil.example/a",
            "https://github.com:8443/a",
            "https://user@github.com/a",
            "https://github.com.evil.example/a",
            "https://github.com/a b",
            "ftp://github.com/a",
        ] {
            assert!(parse_https(bad, HOSTS).is_err(), "{bad} sollte abgelehnt werden");
        }
        // Gleiche Adresse, aber der Host steht nicht in DIESER Liste
        assert!(parse_https("https://api.github.com/x", HOSTS).is_err());
        assert!(parse_https("https://api.github.com/x", &["api.github.com"]).is_ok());
    }

    #[test]
    fn weiterleitungen() {
        let cur = parse_https("https://github.com/a", HOSTS).unwrap();
        assert_eq!(redirect_target(&cur, "/b", HOSTS).unwrap().host, "github.com");
        assert_eq!(redirect_target(&cur, "https://objects.githubusercontent.com/x", HOSTS).unwrap().host, "objects.githubusercontent.com");
        assert!(redirect_target(&cur, "//evil.example/x", HOSTS).is_err());
        assert!(redirect_target(&cur, "http://github.com/x", HOSTS).is_err());
        assert!(redirect_target(&cur, "https://evil.example/x", HOSTS).is_err());
    }
}
