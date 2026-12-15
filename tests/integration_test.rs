use sigmaos_sleep::{parse_interval, quote_locale, sleep_seconds};
use std::process::Command;
use std::time::Instant;

fn sleep_bin(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_sleep"))
        .args(args)
        .output()
        .expect("spawn sleep");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn parse_plain_seconds() {
    // Arrange / Act / Assert
    assert_eq!(parse_interval(b"1"), Some(1.0));
    assert_eq!(parse_interval(b"0.5"), Some(0.5));
    assert_eq!(parse_interval(b".5"), Some(0.5));
    assert_eq!(parse_interval(b"+2"), Some(2.0));
}

#[test]
fn parse_suffixes() {
    // Arrange / Act / Assert
    assert_eq!(parse_interval(b"1s"), Some(1.0));
    assert_eq!(parse_interval(b"2m"), Some(120.0));
    assert_eq!(parse_interval(b"1h"), Some(3600.0));
    assert_eq!(parse_interval(b"1d"), Some(86400.0));
    assert_eq!(parse_interval(b"1.5h"), Some(5400.0));
}

#[test]
fn parse_hex_float_and_exponent() {
    // Arrange / Act / Assert — C strtod accepts hex floats and exponents
    assert_eq!(parse_interval(b"0x1p2"), Some(4.0));
    assert_eq!(parse_interval(b"1e2"), Some(100.0));
    assert_eq!(parse_interval(b"1e-1"), Some(0.1));
}

#[test]
fn parse_leading_whitespace_ok() {
    // Arrange / Act / Assert — strtod skips leading isspace
    assert_eq!(parse_interval(b" 1"), Some(1.0));
    assert_eq!(parse_interval(b"\t2"), Some(2.0));
}

#[test]
fn parse_invalid_inputs() {
    // Arrange / Act / Assert
    for bad in [
        &b""[..],
        b"abc",
        b"nan",
        b"-1",
        b"1ss",
        b"1d0",
        b"1 ",
        b"1S",
        b"1H",
        b"1D",
        b"1M",
        b"s",
        b".",
        b"+",
        b"0x",
        b"1_000",
        b"1,5",
        b"1.sx",
        b"1e",
        b"1e+",
    ] {
        assert_eq!(parse_interval(bad), None, "input: {:?}", bad);
    }
}

#[test]
fn parse_infinity_accepted() {
    // Arrange / Act — strtod returns HUGE_VAL on overflow; C accepts it
    let v = parse_interval(b"inf");
    assert!(v.map(|x| x.is_infinite()).unwrap_or(false));
    assert!(parse_interval(b"1e999")
        .map(|x| x.is_infinite())
        .unwrap_or(false));
}

#[test]
fn sleep_seconds_completes() {
    // Arrange / Act / Assert — tiny sleep returns Ok promptly
    let t = Instant::now();
    sleep_seconds(0.01).unwrap();
    assert!(t.elapsed().as_secs_f64() >= 0.009);
}

#[test]
fn quote_locale_wraps() {
    // Arrange / Act
    let q = quote_locale(b"abc");
    // Assert — locale quotes around content
    let s = String::from_utf8_lossy(&q).into_owned();
    assert!(s.contains("abc"));
    assert!(s.len() > 3);
}

#[test]
fn cli_missing_operand_fails() {
    // Arrange / Act
    let (_out, err, code) = sleep_bin(&[]);
    // Assert
    assert_eq!(code, 1);
    assert!(err.contains("missing operand"));
    assert!(err.contains("Try '"));
}

#[test]
fn cli_double_dash_sleeps_zero() {
    // Arrange / Act — `sleep --` has argc==2: no missing-operand error
    let t = Instant::now();
    let (_out, _err, code) = sleep_bin(&["--"]);
    // Assert
    assert_eq!(code, 0);
    assert!(t.elapsed().as_secs() < 2);
}

#[test]
fn cli_invalid_interval_reports_each_operand() {
    // Arrange / Act
    let (_out, err, code) = sleep_bin(&["abc", "def"]);
    // Assert — one diagnostic per bad operand, then try-help
    assert_eq!(code, 1);
    assert_eq!(err.matches("invalid time interval").count(), 2);
    assert!(err.contains("Try '"));
}

#[test]
fn cli_invalid_option_fails() {
    // Arrange / Act — "-1" is an invalid OPTION, not an interval
    let (_out, err, code) = sleep_bin(&["-1"]);
    // Assert
    assert_eq!(code, 1);
    assert!(err.contains("invalid option"));
}

#[test]
fn cli_help_and_version() {
    // Arrange / Act
    let (hout, _he, hcode) = sleep_bin(&["--help"]);
    let (vout, _ve, vcode) = sleep_bin(&["--version"]);
    // Assert
    assert_eq!(hcode, 0);
    assert_eq!(vcode, 0);
    assert!(hout.contains("Usage: "));
    assert!(hout.contains("SUFFIX"));
    assert!(vout.contains("sleep (GNU coreutils)"));
}

#[test]
fn cli_short_sleep_ok() {
    // Arrange / Act
    let t = Instant::now();
    let (_out, _err, code) = sleep_bin(&["0.01"]);
    // Assert
    assert_eq!(code, 0);
    assert!(t.elapsed().as_secs_f64() >= 0.009);
}
