//! Kleine Registry-Helfer (nur Windows), ohne zusätzliches Crate.
//!
//! Gebraucht für:
//! * IP-Profile: lesen, ob DNS fest eingetragen ist (HKLM, nur lesen)
//! * Autostart: Wert unter HKCU\Software\Microsoft\Windows\CurrentVersion\Run
//!   (HKCU = nur der aktuelle Benutzer, braucht keine Adminrechte)
//! * Windows-Version: DisplayVersion, EditionID, UBR (HKLM, nur lesen)
//! * WebView2-Prüfung beim Start: Versionsnummer "pv" der Runtime (nur lesen)
//! * Modul Infos (nur lesen): Uninstall-Schlüssel (Software), Grafiktreiber,
//!   Secure Boot, Installationsdatum, Tastaturlayouts – über `RegKey`
//! * Modul Leistung (Etappe 4): DWORD/Binärwerte schreiben und löschen. Aufgerufen wird das
//!   **nur** aus `perf/` mit festen Pfaden aus der Whitelist – das Frontend schickt nie einen Pfad.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_BINARY, REG_DWORD,
    REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_QWORD, REG_SZ, RRF_NOEXPAND, RRF_RT_ANY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

#[derive(Debug, Clone, Copy)]
pub enum Root {
    CurrentUser,
    LocalMachine,
}

/// Rust-String → nullterminierter UTF-16-String.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Geöffneter Schlüssel – wird beim Verlassen automatisch geschlossen.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: Der Handle stammt von RegOpenKeyExW und wird genau einmal geschlossen.
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn hkey(root: Root) -> HKEY {
    match root {
        Root::CurrentUser => HKEY_CURRENT_USER,
        Root::LocalMachine => HKEY_LOCAL_MACHINE,
    }
}

/// Öffnen mit Fehlercode (für „Schlüssel fehlt“ ≠ „Fehler“).
fn open_code(root: Root, path: &str, access: u32) -> Result<Key, u32> {
    let path_w = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: path_w ist nullterminiert und lebt bis nach dem Aufruf; key wird beschrieben.
    let r = unsafe { RegOpenKeyExW(hkey(root), path_w.as_ptr(), 0, access, &mut key) };
    if r != ERROR_SUCCESS {
        return Err(r);
    }
    Ok(Key(key))
}

fn open(root: Root, path: &str, access: u32) -> Result<Key, String> {
    open_code(root, path, access).map_err(|r| format!("Registry-Schlüssel nicht lesbar (Fehler {r})."))
}

/// Fehlertext beim Schreiben: „Zugriff verweigert“ (5) eigens benennen.
fn write_error(r: u32) -> String {
    if r == 5 {
        "Zugriff verweigert (Fehler 5).".into()
    } else {
        format!("Registry-Wert konnte nicht geschrieben werden (Fehler {r}).")
    }
}

/// Schlüssel zum Schreiben öffnen; fehlt er, wird er angelegt (nur für feste Pfade aus `perf/`).
fn open_or_create(root: Root, path: &str) -> Result<Key, String> {
    let path_w = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: path_w nullterminiert; Klasse/Sicherheit/Disposition dürfen null sein.
    let r = unsafe {
        RegCreateKeyExW(
            hkey(root),
            path_w.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if r != ERROR_SUCCESS {
        return Err(write_error(r));
    }
    Ok(Key(key))
}

/// Zahl (REG_DWORD) schreiben; der Schlüssel wird bei Bedarf angelegt.
pub fn set_dword(root: Root, path: &str, value: &str, data: u32) -> Result<(), String> {
    let key = open_or_create(root, path)?;
    let name = wide(value);
    let bytes = data.to_le_bytes();
    // SAFETY: bytes lebt bis nach dem Aufruf, Länge 4 passt zu REG_DWORD.
    let r = unsafe { RegSetValueExW(key.0, name.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4) };
    if r != ERROR_SUCCESS {
        return Err(write_error(r));
    }
    Ok(())
}

/// Binärwert (REG_BINARY) schreiben; der Schlüssel wird bei Bedarf angelegt.
pub fn set_binary(root: Root, path: &str, value: &str, data: &[u8]) -> Result<(), String> {
    let key = open_or_create(root, path)?;
    let name = wide(value);
    // SAFETY: data lebt bis nach dem Aufruf, die Länge stimmt.
    let r = unsafe { RegSetValueExW(key.0, name.as_ptr(), 0, REG_BINARY, data.as_ptr(), data.len() as u32) };
    if r != ERROR_SUCCESS {
        return Err(write_error(r));
    }
    Ok(())
}

/// Wert löschen, auch wenn der Schlüssel fehlt (dann gibt es den Wert ja nicht).
pub fn delete_value_if_any(root: Root, path: &str, value: &str) -> Result<(), String> {
    let key = match open_code(root, path, KEY_SET_VALUE) {
        Ok(k) => k,
        Err(ERROR_FILE_NOT_FOUND) => return Ok(()),
        Err(r) => return Err(write_error(r)),
    };
    let name = wide(value);
    // SAFETY: name ist nullterminiert.
    let r = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
    if r != ERROR_SUCCESS && r != ERROR_FILE_NOT_FOUND {
        return Err(write_error(r));
    }
    Ok(())
}

/// Lesen mit Unterscheidung: Ok(None) = Schlüssel oder Wert fehlt, Err = nicht lesbar.
pub fn read_dword_opt(root: Root, path: &str, value: &str) -> Result<Option<u32>, String> {
    match open_code(root, path, KEY_QUERY_VALUE) {
        Err(ERROR_FILE_NOT_FOUND) => Ok(None),
        Err(r) => Err(format!("Registry-Schlüssel nicht lesbar (Fehler {r}).")),
        Ok(_) => read_dword(root, path, value),
    }
}

/// Binärwert lesen: Ok(None) = Schlüssel oder Wert fehlt.
pub fn read_binary_opt(root: Root, path: &str, value: &str) -> Result<Option<Vec<u8>>, String> {
    let key = match open_code(root, path, KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS) {
        Ok(k) => RegKey(k),
        Err(ERROR_FILE_NOT_FOUND) => return Ok(None),
        Err(r) => return Err(format!("Registry-Schlüssel nicht lesbar (Fehler {r}).")),
    };
    Ok(key.raw(value).map(|(_, b)| b))
}

/// Zeichenkette lesen. Ok(None) = Wert existiert nicht.
pub fn read_string(root: Root, path: &str, value: &str) -> Result<Option<String>, String> {
    let key = open(root, path, KEY_QUERY_VALUE)?;
    let name = wide(value);
    let mut size: u32 = 0;
    // SAFETY: Erster Aufruf ohne Puffer fragt nur die Grösse in Bytes ab.
    let r = unsafe {
        RegGetValueW(key.0, std::ptr::null(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size)
    };
    if r == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if r != ERROR_SUCCESS {
        return Err(format!("Registry-Wert nicht lesbar (Fehler {r})."));
    }
    // +1 Reserve, falls der Wert zwischen den Aufrufen wächst (dann Fehler statt Überlauf)
    let mut buf = vec![0u16; size as usize / 2 + 1];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: buf ist `bytes` Bytes gross; RegGetValueW schreibt höchstens so viel.
    let r = unsafe {
        RegGetValueW(
            key.0,
            std::ptr::null(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut c_void,
            &mut bytes,
        )
    };
    if r != ERROR_SUCCESS {
        return Err(format!("Registry-Wert nicht lesbar (Fehler {r})."));
    }
    let len = (bytes as usize / 2).min(buf.len());
    let text = &buf[..len];
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    Ok(Some(String::from_utf16_lossy(&text[..end])))
}

/// Zahl (REG_DWORD) lesen. Ok(None) = Wert existiert nicht.
pub fn read_dword(root: Root, path: &str, value: &str) -> Result<Option<u32>, String> {
    let key = open(root, path, KEY_QUERY_VALUE)?;
    let name = wide(value);
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: `data` ist genau 4 Bytes gross, `size` sagt das RegGetValueW.
    let r = unsafe {
        RegGetValueW(
            key.0,
            std::ptr::null(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    if r == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if r != ERROR_SUCCESS {
        return Err(format!("Registry-Wert nicht lesbar (Fehler {r})."));
    }
    Ok(Some(data))
}

/// Zeichenkette (REG_SZ) schreiben. Der Schlüssel muss existieren (Run tut das immer).
pub fn set_string(root: Root, path: &str, value: &str, data: &str) -> Result<(), String> {
    let key = open(root, path, KEY_SET_VALUE)?;
    let name = wide(value);
    let data_w = wide(data);
    let bytes = (data_w.len() * 2) as u32; // inkl. abschliessender Null, wie verlangt
    // SAFETY: data_w lebt bis nach dem Aufruf, `bytes` passt zur Länge.
    let r = unsafe { RegSetValueExW(key.0, name.as_ptr(), 0, REG_SZ, data_w.as_ptr() as *const u8, bytes) };
    if r != ERROR_SUCCESS {
        return Err(format!("Registry-Wert konnte nicht geschrieben werden (Fehler {r})."));
    }
    Ok(())
}

/// Wert löschen. Gibt es ihn nicht, ist das kein Fehler.
pub fn delete_value(root: Root, path: &str, value: &str) -> Result<(), String> {
    let key = open(root, path, KEY_SET_VALUE)?;
    let name = wide(value);
    // SAFETY: name ist nullterminiert.
    let r = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
    if r != ERROR_SUCCESS && r != ERROR_FILE_NOT_FOUND {
        return Err(format!("Registry-Wert konnte nicht gelöscht werden (Fehler {r})."));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Lesen mit offenem Schlüssel (Modul Infos)
// ---------------------------------------------------------------------------

/// Geöffneter Schlüssel zum Lesen (Werte und Unterschlüssel). Schliesst sich selbst.
pub struct RegKey(Key);

impl RegKey {
    pub fn open(root: Root, path: &str) -> Result<RegKey, String> {
        open(root, path, KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS).map(RegKey)
    }

    /// Unterschlüssel öffnen (relativ zu diesem Schlüssel).
    pub fn sub(&self, name: &str) -> Result<RegKey, String> {
        let name_w = wide(name);
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: self.0 ist ein gültiger Handle, name_w nullterminiert.
        let r = unsafe { RegOpenKeyExW(self.0 .0, name_w.as_ptr(), 0, KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS, &mut key) };
        if r != ERROR_SUCCESS {
            return Err(format!("Registry-Schlüssel nicht lesbar (Fehler {r})."));
        }
        Ok(RegKey(Key(key)))
    }

    /// Namen aller Unterschlüssel (höchstens 10 000 – Schutz vor Endlosschleifen).
    pub fn subkeys(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0u16; 256]; // Schlüsselnamen sind höchstens 255 Zeichen lang
        for index in 0..10_000u32 {
            let mut len = buf.len() as u32;
            // SAFETY: buf hat `len` Zeichen Platz, die übrigen Zeiger dürfen null sein.
            let r = unsafe {
                RegEnumKeyExW(
                    self.0 .0,
                    index,
                    buf.as_mut_ptr(),
                    &mut len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if r != ERROR_SUCCESS {
                break; // ERROR_NO_MORE_ITEMS oder Fehler
            }
            out.push(String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]));
        }
        out
    }

    /// Namen der Unterschlüssel, die `keep` erfüllen – geht bis zu `max_scan` Einträge durch
    /// (für sehr lange Listen wie die CBS-Pakete), behält aber höchstens 1000 Namen.
    pub fn subkeys_matching(&self, keep: impl Fn(&str) -> bool, max_scan: u32) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0u16; 256];
        for index in 0..max_scan {
            let mut len = buf.len() as u32;
            // SAFETY: wie in `subkeys`.
            let r = unsafe {
                RegEnumKeyExW(
                    self.0 .0,
                    index,
                    buf.as_mut_ptr(),
                    &mut len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if r != ERROR_SUCCESS {
                break;
            }
            let name = String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]);
            if keep(&name) {
                out.push(name);
                if out.len() >= 1000 {
                    break;
                }
            }
        }
        out
    }

    /// Schlüssel öffnen, wenn er existiert: Ok(None) = fehlt.
    pub fn open_opt(root: Root, path: &str) -> Result<Option<RegKey>, String> {
        match open_code(root, path, KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS) {
            Ok(k) => Ok(Some(RegKey(k))),
            Err(ERROR_FILE_NOT_FOUND) => Ok(None),
            Err(r) => Err(format!("Registry-Schlüssel nicht lesbar (Fehler {r}).")),
        }
    }

    /// Namen aller Werte (höchstens 2000; Namen bis 16 383 Zeichen laut Doku).
    pub fn value_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = vec![0u16; 16_384];
        for index in 0..2000u32 {
            let mut len = buf.len() as u32;
            // SAFETY: buf hat `len` Zeichen Platz; Typ/Daten werden nicht abgefragt (null).
            let r = unsafe {
                RegEnumValueW(
                    self.0 .0,
                    index,
                    buf.as_mut_ptr(),
                    &mut len,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if r != ERROR_SUCCESS {
                break; // ERROR_NO_MORE_ITEMS oder Fehler
            }
            out.push(String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]));
        }
        out
    }

    /// Rohwert: (Typ, Bytes). None = Wert fehlt oder nicht lesbar.
    fn raw(&self, value: &str) -> Option<(u32, Vec<u8>)> {
        let name = wide(value);
        let mut kind = 0u32;
        let mut size = 0u32;
        // SAFETY: Erster Aufruf ohne Puffer fragt Typ und Grösse ab.
        let r = unsafe {
            RegGetValueW(self.0 .0, std::ptr::null(), name.as_ptr(), RRF_RT_ANY | RRF_NOEXPAND, &mut kind, std::ptr::null_mut(), &mut size)
        };
        if r != ERROR_SUCCESS || size > 1 << 20 {
            return None;
        }
        let mut buf = vec![0u8; size as usize + 2];
        let mut bytes = buf.len() as u32;
        // SAFETY: buf ist `bytes` Bytes gross.
        let r = unsafe {
            RegGetValueW(
                self.0 .0,
                std::ptr::null(),
                name.as_ptr(),
                RRF_RT_ANY | RRF_NOEXPAND,
                &mut kind,
                buf.as_mut_ptr() as *mut c_void,
                &mut bytes,
            )
        };
        if r != ERROR_SUCCESS {
            return None;
        }
        buf.truncate((bytes as usize).min(buf.len()));
        Some((kind, buf))
    }

    /// Zeichenkette (REG_SZ oder REG_EXPAND_SZ, nicht aufgelöst).
    pub fn string(&self, value: &str) -> Option<String> {
        let (kind, bytes) = self.raw(value)?;
        if kind != REG_SZ && kind != REG_EXPAND_SZ {
            return None;
        }
        let wide: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
        Some(String::from_utf16_lossy(&wide[..end]))
    }

    /// Zahl: REG_DWORD, REG_QWORD oder REG_BINARY mit 4/8 Bytes (Grafiktreiber
    /// speichern die Speichergrösse je nach Hersteller unterschiedlich).
    pub fn number(&self, value: &str) -> Option<u64> {
        let (kind, b) = self.raw(value)?;
        match (kind, b.len()) {
            (REG_DWORD, 4..) | (REG_BINARY, 4..=7) => Some(u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))),
            (REG_QWORD, 8..) | (REG_BINARY, 8..) => Some(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])),
            _ => None,
        }
    }
}
