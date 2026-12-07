//! Lesen und Schreiben der Whitelist-Einträge (die dünne Windows-Schicht).
//!
//! Hier steht **keine** Entscheidung, was geschrieben wird – das macht der Plan. Diese Funktionen
//! kennen nur die festen Speicherorte aus `Def::store`; Pfade und Werte kommen nie vom Frontend.

use super::power::PowerInfo;
use super::{Def, PerfValue, Read};

/// Energie-Eckdaten einmal pro Lesung (aktiver Plan, vorhandene Pläne, Energiemodus, Ruhezustand).
pub fn power_info() -> PowerInfo {
    imp::power_info()
}

/// Aktuellen Rohwert lesen.
pub fn read(d: &Def, info: &PowerInfo) -> Read {
    imp::read(d, info)
}

/// Ist die Einstellung durch eine Richtlinie gesperrt? Some(Grund). Liest nur.
pub fn policy_lock(d: &Def) -> Option<String> {
    imp::policy_lock(d)
}

/// Einen Wert schreiben. Nur aus `exec.rs` mit einem geplanten Schritt aufgerufen.
pub fn write(d: &Def, v: &PerfValue) -> Result<(), String> {
    imp::write(d, v)
}

pub const POLICY_TEXT: &str = "Durch Richtlinie festgelegt – Sys-Conf ändert das nicht.";

#[cfg(windows)]
mod imp {
    use super::super::power::PowerInfo;
    use super::super::visual::{Spi, SpiStyle, TRANSPARENCY};
    use super::super::{guid_str, parse_guid, Def, Hive, PerfValue, Read, Store};
    use super::POLICY_TEXT;
    use crate::winreg::{delete_value_if_any, read_dword_opt, set_dword, Root};
    use crate::winutil::wide;
    use std::ffi::c_void;
    use std::sync::OnceLock;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{LocalFree, ERROR_ACCESS_DISABLED_BY_POLICY, ERROR_SUCCESS};
    use windows_sys::Win32::System::Power::{
        GetPwrCapabilities, PowerEnumerate, PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerReadFriendlyName,
        PowerSetActiveScheme, PowerSettingAccessCheck, PowerWriteACValueIndex, PowerWriteDCValueIndex, ACCESS_AC_POWER_SETTING_INDEX,
        ACCESS_DC_POWER_SETTING_INDEX, ACCESS_SCHEME, SYSTEM_POWER_CAPABILITIES,
    };

    fn root(h: Hive) -> Root {
        match h {
            Hive::User => Root::CurrentUser,
            Hive::Machine => Root::LocalMachine,
        }
    }

    fn g(v: u128) -> GUID {
        GUID::from_u128(v)
    }

    fn to_u128(x: &GUID) -> u128 {
        (u128::from(x.data1) << 96) | (u128::from(x.data2) << 80) | (u128::from(x.data3) << 64) | u128::from(u64::from_be_bytes(x.data4))
    }

    fn err(what: &str, code: u32) -> String {
        if code == 5 {
            format!("{what}: Zugriff verweigert (Fehler 5).")
        } else {
            format!("{what}: Fehler {code}.")
        }
    }

    // --- Energiemodus (dynamisch aus powrprof.dll, erst ab Windows 11 dokumentiert) ----------

    type GetMode = unsafe extern "system" fn(*mut GUID) -> u32;
    type SetMode = unsafe extern "system" fn(*const GUID) -> u32;

    struct ModeFns {
        get_ac: GetMode,
        get_dc: GetMode,
        set_ac: SetMode,
        set_dc: SetMode,
    }

    /// Lädt powrprof.dll mit vollem Pfad aus System32 und sucht die vier Funktionen.
    fn mode_fns() -> Option<&'static ModeFns> {
        static FNS: OnceLock<Option<ModeFns>> = OnceLock::new();
        FNS.get_or_init(|| {
            use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW};
            use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
            let mut buf = [0u16; 260];
            // SAFETY: buf hat die angegebene Länge.
            let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
            if n == 0 || n >= buf.len() {
                return None;
            }
            let path = wide(&format!(r"{}\powrprof.dll", String::from_utf16_lossy(&buf[..n])));
            // SAFETY: vollständiger Pfad; das Modul bleibt geladen (wird nie freigegeben).
            let lib = unsafe { LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), 0) };
            if lib.is_null() {
                return None;
            }
            let get = |name: &[u8]| {
                // SAFETY: name ist nullterminiert (b"…\0").
                unsafe { GetProcAddress(lib, name.as_ptr()) }
            };
            let (ga, gd, sa, sd) = (
                get(b"PowerGetUserConfiguredACPowerMode\0")?,
                get(b"PowerGetUserConfiguredDCPowerMode\0")?,
                get(b"PowerSetUserConfiguredACPowerMode\0")?,
                get(b"PowerSetUserConfiguredDCPowerMode\0")?,
            );
            // SAFETY: Signaturen laut Microsoft-Doku (powrprof.h): DWORD f(GUID*) bzw. DWORD f(const GUID*).
            Some(unsafe {
                ModeFns {
                    get_ac: std::mem::transmute::<unsafe extern "system" fn() -> isize, GetMode>(ga),
                    get_dc: std::mem::transmute::<unsafe extern "system" fn() -> isize, GetMode>(gd),
                    set_ac: std::mem::transmute::<unsafe extern "system" fn() -> isize, SetMode>(sa),
                    set_dc: std::mem::transmute::<unsafe extern "system" fn() -> isize, SetMode>(sd),
                }
            })
        })
        .as_ref()
    }

    fn get_mode(ac: bool) -> Result<String, String> {
        let f = mode_fns().ok_or("Energiemodus nicht vorhanden")?;
        let mut out = g(0);
        // SAFETY: out ist ein gültiger GUID-Puffer.
        let r = unsafe { if ac { (f.get_ac)(&mut out) } else { (f.get_dc)(&mut out) } };
        if r != ERROR_SUCCESS {
            return Err(err("Energiemodus nicht lesbar", r));
        }
        Ok(guid_str(to_u128(&out)))
    }

    fn set_mode(ac: bool, v: &str) -> Result<(), String> {
        let f = mode_fns().ok_or("Energiemodus nicht vorhanden")?;
        let guid = g(parse_guid(v).ok_or("Ungültiger Energiemodus.")?);
        // SAFETY: guid lebt bis nach dem Aufruf.
        let r = unsafe { if ac { (f.set_ac)(&guid) } else { (f.set_dc)(&guid) } };
        if r != ERROR_SUCCESS {
            return Err(err("Energiemodus nicht gesetzt", r));
        }
        Ok(())
    }

    // --- Pläne ------------------------------------------------------------------------------

    fn active_scheme() -> Result<u128, String> {
        let mut p: *mut GUID = std::ptr::null_mut();
        // SAFETY: Windows legt den GUID an; wir geben ihn mit LocalFree frei.
        let r = unsafe { PowerGetActiveScheme(std::ptr::null_mut(), &mut p) };
        if r != ERROR_SUCCESS || p.is_null() {
            return Err(err("Aktiver Energiesparplan nicht lesbar", r));
        }
        // SAFETY: p zeigt auf einen gültigen GUID.
        let v = to_u128(unsafe { &*p });
        // SAFETY: von PowerGetActiveScheme angelegt.
        unsafe { LocalFree(p.cast()) };
        Ok(v)
    }

    fn friendly_name(scheme: &GUID) -> String {
        let mut size = 0u32;
        // SAFETY: Erster Aufruf ohne Puffer fragt die Grösse ab.
        let r = unsafe { PowerReadFriendlyName(std::ptr::null_mut(), scheme, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), &mut size) };
        if r != ERROR_SUCCESS || size == 0 || size > 4096 {
            return String::new();
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        let mut bytes = (buf.len() * 2) as u32;
        // SAFETY: buf hat `bytes` Bytes.
        let r = unsafe { PowerReadFriendlyName(std::ptr::null_mut(), scheme, std::ptr::null(), std::ptr::null(), buf.as_mut_ptr().cast(), &mut bytes) };
        if r != ERROR_SUCCESS {
            return String::new();
        }
        crate::winutil::from_wide(&buf)
    }

    fn schemes() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for index in 0..64u32 {
            let mut buf = g(0);
            let mut size = std::mem::size_of::<GUID>() as u32;
            // SAFETY: buf ist ein GUID-Puffer der angegebenen Grösse.
            let r = unsafe { PowerEnumerate(std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), ACCESS_SCHEME, index, (&mut buf as *mut GUID).cast(), &mut size) };
            if r != ERROR_SUCCESS {
                break; // ERROR_NO_MORE_ITEMS
            }
            out.push((guid_str(to_u128(&buf)), friendly_name(&buf)));
        }
        out
    }

    fn read_timeout(ac: bool, sub: u128, setting: u128) -> Result<u32, String> {
        let scheme = g(active_scheme()?);
        let mut v = 0u32;
        // SAFETY: alle GUIDs leben bis nach dem Aufruf, v wird beschrieben.
        let r = unsafe {
            if ac {
                PowerReadACValueIndex(std::ptr::null_mut(), &scheme, &g(sub), &g(setting), &mut v)
            } else {
                PowerReadDCValueIndex(std::ptr::null_mut(), &scheme, &g(sub), &g(setting), &mut v)
            }
        };
        if r != ERROR_SUCCESS {
            return Err(err("Zeitlimit nicht lesbar", r));
        }
        Ok(v)
    }

    fn write_timeout(ac: bool, sub: u128, setting: u128, secs: u32) -> Result<(), String> {
        let scheme = g(active_scheme()?);
        // SAFETY: alle GUIDs leben bis nach dem Aufruf.
        let r = unsafe {
            if ac {
                PowerWriteACValueIndex(std::ptr::null_mut(), &scheme, &g(sub), &g(setting), secs)
            } else {
                PowerWriteDCValueIndex(std::ptr::null_mut(), &scheme, &g(sub), &g(setting), secs)
            }
        };
        if r != ERROR_SUCCESS {
            return Err(err("Zeitlimit nicht gesetzt", r));
        }
        // Laut Doku wirken Änderungen am aktiven Plan erst nach PowerSetActiveScheme.
        // SAFETY: scheme lebt bis nach dem Aufruf.
        let r = unsafe { PowerSetActiveScheme(std::ptr::null_mut(), &scheme) };
        if r != ERROR_SUCCESS {
            return Err(err("Zeitlimit gespeichert, aber nicht aktiviert", r));
        }
        Ok(())
    }

    pub fn power_info() -> PowerInfo {
        let build = crate::winver::get_windows_version().build;
        let power_mode = build >= crate::winver::WIN11_BUILD && mode_fns().is_some() && get_mode(true).is_ok();
        let mut caps: SYSTEM_POWER_CAPABILITIES = unsafe { std::mem::zeroed() };
        // SAFETY: caps ist ein gültiger Puffer.
        let hibernate = unsafe { GetPwrCapabilities(&mut caps) }.then_some(caps.SystemS4 && caps.HiberFilePresent);
        PowerInfo { power_mode, active_scheme: active_scheme().ok().map(guid_str), schemes: schemes(), hibernate }
    }

    // --- SystemParametersInfoW -------------------------------------------------------------

    fn spi_get(s: Spi) -> Result<bool, String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, ANIMATIONINFO};
        if s.style == SpiStyle::Animation {
            let mut ai = ANIMATIONINFO { cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: 0 };
            // SAFETY: laut Doku: pvParam → ANIMATIONINFO, uiParam = cbSize.
            let ok = unsafe { SystemParametersInfoW(s.get, ai.cbSize, (&mut ai as *mut ANIMATIONINFO).cast(), 0) };
            return if ok != 0 { Ok(ai.iMinAnimate != 0) } else { Err("Nicht lesbar.".into()) };
        }
        let mut b: i32 = 0;
        // SAFETY: laut Doku zeigt pvParam bei allen GET-Werten hier auf ein BOOL.
        let ok = unsafe { SystemParametersInfoW(s.get, 0, (&mut b as *mut i32).cast(), 0) };
        if ok != 0 {
            Ok(b != 0)
        } else {
            Err("Nicht lesbar.".into())
        }
    }

    fn spi_set(s: Spi, on: bool) -> Result<(), String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, ANIMATIONINFO, SPIF_UPDATEINIFILE};
        // SAFETY: Werteübergabe je Konstante wie in der Microsoft-Doku (siehe SpiStyle).
        let ok = unsafe {
            match s.style {
                SpiStyle::PvBool => SystemParametersInfoW(s.set, 0, on as usize as *mut c_void, SPIF_UPDATEINIFILE),
                SpiStyle::UiBool => SystemParametersInfoW(s.set, on as u32, std::ptr::null_mut(), SPIF_UPDATEINIFILE),
                SpiStyle::Animation => {
                    let mut ai = ANIMATIONINFO { cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: on as i32 };
                    SystemParametersInfoW(s.set, ai.cbSize, (&mut ai as *mut ANIMATIONINFO).cast(), SPIF_UPDATEINIFILE)
                }
                SpiStyle::ReadOnly => return Err("Nur Anzeige.".into()),
            }
        };
        if ok == 0 {
            return Err("Windows hat die Änderung abgelehnt.".into());
        }
        broadcast(s.set as usize, None);
        Ok(())
    }

    /// WM_SETTINGCHANGE an alle Fenster – mit Zeitlimit, hängende Fenster werden übersprungen.
    fn broadcast(wparam: usize, area: Option<&str>) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
        let text = area.map(wide);
        let lparam = text.as_ref().map(|t| t.as_ptr() as isize).unwrap_or(0);
        let mut result = 0usize;
        // SAFETY: text lebt bis nach dem Aufruf; höchstens 1 s pro Fenster.
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, wparam, lparam, SMTO_ABORTIFHUNG, 1000, &mut result) };
    }

    // --- Lesen/Schreiben ---------------------------------------------------------------------

    pub fn read(d: &Def, info: &PowerInfo) -> Read {
        match d.store {
            Store::Reg(r) => match read_dword_opt(root(r.hive), r.path, r.name) {
                Ok(None) => Read::Value(PerfValue::Unset),
                Ok(Some(x)) if x == r.on => Read::Value(PerfValue::Bool(true)),
                Ok(Some(x)) if x == r.off => Read::Value(PerfValue::Bool(false)),
                Ok(Some(x)) => Read::Error(format!("Unerwarteter Wert {x} – wird nicht angefasst.")),
                Err(e) => Read::Error(e),
            },
            Store::RegChoice(c) => match read_dword_opt(root(c.hive), c.path, c.name) {
                Ok(None) => Read::Value(PerfValue::Unset),
                Ok(Some(x)) if c.label(x).is_some() => Read::Value(PerfValue::Num(x)),
                Ok(Some(x)) => Read::Error(format!("Unerwarteter Wert {x} – wird nicht angefasst.")),
                Err(e) => Read::Error(e),
            },
            Store::Spi(s) => match spi_get(s) {
                Ok(b) => Read::Value(PerfValue::Bool(b)),
                Err(e) => Read::Error(e),
            },
            Store::PowerMode { ac } => {
                if !info.power_mode {
                    return Read::Missing("Den Windows-Energiemodus gibt es auf diesem System nicht – hier werden Energiesparpläne umgestellt.".into());
                }
                match get_mode(ac) {
                    Ok(gs) => Read::Value(PerfValue::Guid(gs)),
                    Err(e) => Read::Error(e),
                }
            }
            Store::Scheme => match &info.active_scheme {
                Some(s) => Read::Value(PerfValue::Guid(s.clone())),
                None => Read::Error("Aktiver Energiesparplan nicht lesbar.".into()),
            },
            Store::Timeout { ac, sub, setting } => match read_timeout(ac, sub, setting) {
                Ok(v) => Read::Value(PerfValue::Num(v)),
                Err(e) => Read::Error(e),
            },
        }
    }

    pub fn policy_lock(d: &Def) -> Option<String> {
        for p in d.policies {
            if let Ok(Some(v)) = read_dword_opt(root(p.hive), p.path, p.name) {
                if p.locks.contains(&v) {
                    return Some(POLICY_TEXT.into());
                }
            }
        }
        match d.store {
            Store::Timeout { ac, setting, .. } => {
                let flag = if ac { ACCESS_AC_POWER_SETTING_INDEX } else { ACCESS_DC_POWER_SETTING_INDEX };
                // SAFETY: GUID lebt bis nach dem Aufruf. Laut Doku: ERROR_ACCESS_DISABLED_BY_POLICY = Richtlinie.
                let r = unsafe { PowerSettingAccessCheck(flag, &g(setting)) };
                (r == ERROR_ACCESS_DISABLED_BY_POLICY).then(|| POLICY_TEXT.into())
            }
            // power.admx „Select an active power plan“ (ungeprüft, siehe PR)
            Store::Scheme => matches!(read_dword_opt(Root::LocalMachine, r"SOFTWARE\Policies\Microsoft\Power\PowerSettings", "ActivePowerScheme"), Ok(Some(_)))
                .then(|| POLICY_TEXT.into())
                .or_else(|| {
                    crate::winreg::read_string(Root::LocalMachine, r"SOFTWARE\Policies\Microsoft\Power\PowerSettings", "ActivePowerScheme")
                        .ok()
                        .flatten()
                        .filter(|s| !s.trim().is_empty())
                        .map(|_| POLICY_TEXT.into())
                }),
            _ => None,
        }
    }

    pub fn write(d: &Def, v: &PerfValue) -> Result<(), String> {
        match (d.store, v) {
            (Store::Reg(r), PerfValue::Bool(b)) => {
                set_dword(root(r.hive), r.path, r.name, if *b { r.on } else { r.off })?;
                if d.id == TRANSPARENCY {
                    broadcast(0, Some("ImmersiveColorSet"));
                }
                Ok(())
            }
            (Store::Reg(r), PerfValue::Unset) => {
                delete_value_if_any(root(r.hive), r.path, r.name)?;
                if d.id == TRANSPARENCY {
                    broadcast(0, Some("ImmersiveColorSet"));
                }
                Ok(())
            }
            // Nur bekannte Werte (der Plan hat sie schon geprüft – hier ein zweites Mal)
            (Store::RegChoice(c), PerfValue::Num(n)) if c.label(*n).is_some() => set_dword(root(c.hive), c.path, c.name, *n),
            (Store::RegChoice(c), PerfValue::Unset) => delete_value_if_any(root(c.hive), c.path, c.name),
            (Store::Spi(s), PerfValue::Bool(b)) => spi_set(s, *b),
            (Store::PowerMode { ac }, PerfValue::Guid(gs)) => set_mode(ac, gs),
            (Store::Scheme, PerfValue::Guid(gs)) => {
                let scheme = g(parse_guid(gs).ok_or("Ungültiger Plan.")?);
                // SAFETY: scheme lebt bis nach dem Aufruf.
                let r = unsafe { PowerSetActiveScheme(std::ptr::null_mut(), &scheme) };
                if r != ERROR_SUCCESS {
                    return Err(err("Energiesparplan nicht gesetzt", r));
                }
                Ok(())
            }
            (Store::Timeout { ac, sub, setting }, PerfValue::Num(n)) => write_timeout(ac, sub, setting, *n),
            _ => Err("Ungültiger Wert für diese Einstellung.".into()),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::super::power::PowerInfo;
    use super::super::{Def, PerfValue, Read};
    const ONLY: &str = "Nur unter Windows verfügbar.";
    pub fn power_info() -> PowerInfo {
        PowerInfo::default()
    }
    pub fn read(_d: &Def, _info: &PowerInfo) -> Read {
        Read::Missing(ONLY.into())
    }
    pub fn policy_lock(_d: &Def) -> Option<String> {
        None
    }
    pub fn write(_d: &Def, _v: &PerfValue) -> Result<(), String> {
        Err(ONLY.into())
    }
}
