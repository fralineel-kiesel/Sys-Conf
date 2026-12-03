//! de-CH-Formate für die Werte der Befunde (gleich wie `src/format.ts`):
//! Tausendertrenner ' und Dezimalpunkt, Bytes in 1024er-Schritten wie im Explorer,
//! Datum TT.MM.JJJJ. Rein und getestet.

/// 1234567.8 → "1'234'567.8"
pub fn num(v: f64, decimals: usize) -> String {
    if !v.is_finite() {
        return "–".into();
    }
    let fixed = format!("{:.*}", decimals, v.abs());
    let (int, frac) = match fixed.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (fixed.clone(), None),
    };
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('\'');
        }
        grouped.push(c);
    }
    let zero = fixed.chars().all(|c| c == '0' || c == '.');
    let sign = if v < 0.0 && !zero { "-" } else { "" };
    match frac {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

pub const GIB: u64 = 1024 * 1024 * 1024;

/// Bytes → "476 GB", "15.7 GB", "512 MB"
pub fn bytes(b: u64) -> String {
    const UNITS: [&str; 6] = ["Bytes", "KB", "MB", "GB", "TB", "PB"];
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        return format!("{} Bytes", num(v, 0));
    }
    let rounded = (v * 10.0).round() / 10.0;
    let dec = if v >= 100.0 || rounded.fract() == 0.0 { 0 } else { 1 };
    format!("{} {}", num(v, dec), UNITS[u])
}

/// Tage seit 1970-01-01 → (Jahr, Monat, Tag) – Algorithmus „civil_from_days“ (H. Hinnant).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (Jahr, Monat, Tag) → Tage seit 1970-01-01 (Umkehrung von `civil_from_days`).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Unix-Sekunden (UTC) → "02.12.2026"
pub fn date(unix: i64) -> String {
    let (y, m, d) = civil_from_days(unix.div_euclid(86_400));
    format!("{d:02}.{m:02}.{y}")
}

/// Tage seit 1970 → "13.10.2026"
pub fn date_days(days: i64) -> String {
    date(days * 86_400)
}

/// Einzahl/Mehrzahl: (1, "Tag", "Tagen") → "1 Tag"
pub fn count(n: u64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{} {many}", num(n as f64, 0))
    }
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen() {
        assert_eq!(num(1_234_567.8, 1), "1'234'567.8");
        assert_eq!(num(999.0, 0), "999");
        assert_eq!(num(1000.0, 0), "1'000");
        assert_eq!(num(-0.01, 0), "0");
        assert_eq!(num(f64::NAN, 0), "–");
    }

    #[test]
    fn bytes_wie_explorer() {
        assert_eq!(bytes(512 * 1024 * 1024), "512 MB");
        assert_eq!(bytes(16 * GIB), "16 GB");
        assert_eq!(bytes(15 * GIB + GIB / 2 + GIB / 5), "15.7 GB");
        assert_eq!(bytes(476 * GIB + 100), "476 GB");
        assert_eq!(bytes(10), "10 Bytes");
    }

    #[test]
    fn datum() {
        assert_eq!(date(0), "01.01.1970");
        assert_eq!(date(1_796_169_600 + 3600), "02.12.2026");
        for days in [-1000, 0, 1, 19_000, 20_739, 30_000] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(date_days(days_from_civil(2026, 10, 13)), "13.10.2026");
        assert_eq!(days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28), 2, "Schaltjahr");
    }

    #[test]
    fn mehrzahl() {
        assert_eq!(count(1, "Tag", "Tagen"), "1 Tag");
        assert_eq!(count(3, "Tag", "Tagen"), "3 Tagen");
    }
}
