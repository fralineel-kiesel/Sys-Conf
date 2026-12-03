//! Kleine Helfer für die Windows-API (nur Windows): UTF-16-Umwandlung und
//! Handles, die sich beim Verlassen selbst schliessen.

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};

/// Rust-String → nullterminierter UTF-16-String.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// UTF-16-Puffer → String (bis zur ersten 0).
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Nullterminierter UTF-16-Zeiger → String. Null-Zeiger → leer.
///
/// # Safety
/// `p` muss null sein oder auf einen gültigen, nullterminierten UTF-16-String zeigen.
pub unsafe fn from_wide_ptr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    // Obergrenze als Schutz, falls die Null fehlt
    while len < 32_768 && *p.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}

/// Datei-/Geräte-Handle, das sich selbst schliesst.
pub struct OwnedHandle(pub HANDLE);

impl OwnedHandle {
    /// None, wenn CreateFile gescheitert ist (INVALID_HANDLE_VALUE oder null).
    pub fn new(h: HANDLE) -> Option<Self> {
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(OwnedHandle(h))
        }
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: Der Handle ist gültig und wird genau einmal geschlossen.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Unterdrückt für diesen Thread Windows-Fehlerdialoge wie „Legen Sie einen
/// Datenträger ein“ (leeres Kartenlesegerät) – stellt den alten Zustand wieder her.
pub struct NoErrorDialogs(u32);

impl NoErrorDialogs {
    pub fn new() -> Self {
        use windows_sys::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX};
        let mut old = 0u32;
        // SAFETY: einfacher Aufruf, `old` wird beschrieben.
        unsafe {
            SetThreadErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX, &mut old);
        }
        NoErrorDialogs(old)
    }
}

impl Drop for NoErrorDialogs {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Diagnostics::Debug::SetThreadErrorMode;
        // SAFETY: setzt nur den gemerkten Modus zurück.
        unsafe {
            SetThreadErrorMode(self.0, std::ptr::null_mut());
        }
    }
}
