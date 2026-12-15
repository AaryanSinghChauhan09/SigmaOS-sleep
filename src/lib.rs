// SPDX-License-Identifier: GPL-3.0-or-later
//! Faithful port of GNU coreutils `sleep` (src/sleep.c): xstrtod interval
//! parsing via libc strtod (hex floats, inf/nan, ERANGE tolerance),
//! s/m/h/d suffix scaling, per-operand "invalid time interval" errors
//! with locale quoting, operand summation, and xnanosleep with EINTR
//! retry.

use std::env;
use std::sync::OnceLock;

/// apply_suffix multiplier table.
fn suffix_multiplier(c: u8) -> Option<f64> {
    Some(match c {
        0 | b's' => 1.0,
        b'm' => 60.0,
        b'h' => 3600.0,
        b'd' => 86400.0,
        _ => return None,
    })
}

/// Parse one NUMBER[SUFFIX] operand like sleep.c:
/// xstrtod must succeed (ERANGE tolerated), value must be >= 0, at most
/// one trailing char which must be a valid suffix.
/// Returns the scaled seconds, or None when invalid.
pub fn parse_interval(arg: &[u8]) -> Option<f64> {
    // libc strtod gives exact C semantics (hex floats, inf/infinity,
    // nan, leading whitespace, ERANGE -> +/-HUGE_VAL).
    let (val, end_off) = strtod_c(arg)?;
    // !(0 <= s) in C — rejects negatives and NaN
    if val < 0.0 || val.is_nan() {
        return None;
    }
    let rest = &arg[end_off..];
    if rest.len() > 1 {
        return None;
    }
    let suffix = rest.first().copied().unwrap_or(0);
    let mult = suffix_multiplier(suffix)?;
    Some(val * mult)
}

fn strtod_c(arg: &[u8]) -> Option<(f64, usize)> {
    // NUL-terminate for strtod
    let mut buf = arg.to_vec();
    buf.push(0);
    let ptr = buf.as_ptr() as *const libc::c_char;
    unsafe {
        let mut end: *mut libc::c_char = std::ptr::null_mut();
        let v = libc::strtod(ptr, &mut end);
        if std::ptr::eq(end, ptr) {
            // no conversion performed — but strtod may set end==ptr on
            // total failure; xstrtod treats that as invalid
            return None;
        }
        if v.is_nan() {
            // strtod returns NAN for "nan" — parse_interval's >=0 check
            // rejects it; report the consumed length anyway
        }
        let off = end as usize - buf.as_ptr() as usize;
        Some((v, off))
    }
}

/// xnanosleep: sleep `seconds` (f64) with EINTR retry, like gnulib.
/// Returns Err(errno_string) on non-EINTR failure.
pub fn sleep_seconds(seconds: f64) -> Result<(), String> {
    // dtotimespec: floor seconds, fractional -> nsec
    let secs = if seconds.is_finite() {
        seconds.floor()
    } else {
        // inf -> effectively forever; clamp to i64::MAX seconds
        i64::MAX as f64
    };
    let frac = if seconds.is_finite() {
        seconds - secs
    } else {
        0.0
    };
    let mut ts = libc::timespec {
        tv_sec: secs as libc::time_t,
        tv_nsec: (frac * 1e9).round() as libc::c_long,
    };
    if ts.tv_nsec >= 1_000_000_000 {
        ts.tv_sec += 1;
        ts.tv_nsec -= 1_000_000_000;
    }
    loop {
        let mut rem = ts;
        let rc = unsafe { libc::nanosleep(&ts, &mut rem) };
        if rc == 0 {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() == Some(libc::EINTR) {
            ts = rem;
            continue;
        }
        return Err(errno_text(&e));
    }
}

fn errno_text(e: &std::io::Error) -> String {
    let s = e.to_string();
    match s.rfind(" (os error") {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

// ---------------------------------------------------------------------------
// locale_quoting_style for the invalid-interval diagnostic
// ---------------------------------------------------------------------------

fn is_utf8_locale() -> bool {
    static UTF8: OnceLock<bool> = OnceLock::new();
    *UTF8.get_or_init(|| {
        if let Ok(out) = std::process::Command::new("locale")
            .arg("charmap")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        {
            if out.status.success() {
                let cs = String::from_utf8_lossy(&out.stdout).to_ascii_uppercase();
                let cs = cs.trim();
                if cs.contains("UTF-8") || cs.contains("UTF8") {
                    return true;
                }
                if !cs.is_empty() {
                    return false;
                }
            }
        }
        for var in ["LC_ALL", "LC_CTYPE", "LANG"] {
            if let Ok(v) = env::var(var) {
                if v.is_empty() {
                    continue;
                }
                let u = v.to_ascii_uppercase();
                return u.contains("UTF-8") || u.contains("UTF8");
            }
        }
        false
    })
}

/// locale_quoting_style for arbitrary bytes (simplified: printable ASCII
/// and valid UTF-8 pass through; controls get C escapes).
pub fn quote_locale(arg: &[u8]) -> Vec<u8> {
    let (lq, rq): (&[u8], &[u8]) = if is_utf8_locale() {
        ("\u{2018}".as_bytes(), "\u{2019}".as_bytes())
    } else {
        (b"'", b"'")
    };
    let mut out = Vec::new();
    out.extend_from_slice(lq);
    let mut i = 0;
    while i < arg.len() {
        let b = arg[i];
        if b >= 0x80 {
            let len = utf8_len(b);
            if i + len <= arg.len() {
                if let Ok(s) = std::str::from_utf8(&arg[i..i + len]) {
                    if s.chars().next().map(|c| !c.is_control()).unwrap_or(false) {
                        out.extend_from_slice(&arg[i..i + len]);
                        i += len;
                        continue;
                    }
                }
            }
            out.extend_from_slice(format!("\\x{b:02x}").as_bytes());
            i += 1;
            continue;
        }
        match b {
            0 => out.extend_from_slice(b"\\0"),
            7 => out.extend_from_slice(b"\\a"),
            8 => out.extend_from_slice(b"\\b"),
            b'\t' => out.extend_from_slice(b"\\t"),
            b'\n' => out.extend_from_slice(b"\\n"),
            11 => out.extend_from_slice(b"\\v"),
            12 => out.extend_from_slice(b"\\f"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x20..=0x7e => out.push(b),
            _ => out.extend_from_slice(format!("\\x{b:02x}").as_bytes()),
        }
        i += 1;
    }
    out.extend_from_slice(rq);
    out
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b < 0xe0 {
        2
    } else if b < 0xf0 {
        3
    } else {
        4
    }
}

/// Whether LC_MESSAGES resolves to an English locale. GNU suppresses
/// the --help "Report any translation bugs" line for en_* locales only.
/// Uses `locale` so invalid locale names fall back to "C" exactly like
/// setlocale(LC_ALL, "").
pub fn lc_messages_is_en() -> bool {
    use std::sync::OnceLock;
    static EN: OnceLock<bool> = OnceLock::new();
    *EN.get_or_init(|| {
        let Ok(out) = std::process::Command::new("locale")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        s.lines().any(|l| {
            l.strip_prefix("LC_MESSAGES=")
                .map(|v| v.trim().trim_matches('"').starts_with("en_"))
                .unwrap_or(false)
        })
    })
}
