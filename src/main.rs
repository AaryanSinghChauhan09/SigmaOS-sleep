// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI for the SigmaOS `sleep` port — faithful to GNU coreutils sleep:
//! getopt_long with empty optstring (only --help/--version exist),
//! per-operand xstrtod interval parsing with s/m/h/d suffixes,
//! "invalid time interval" diagnostics, operand summation, xnanosleep.
#![forbid(unsafe_code)]

use sigmaos_sleep::{parse_interval, quote_locale, sleep_seconds};
use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

fn prog() -> Vec<u8> {
    env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"sleep".to_vec())
}

fn with_translation_note_bytes(mut out: Vec<u8>) -> Vec<u8> {
    if !sigmaos_sleep::lc_messages_is_en() {
        let marker = b"\nFull documentation";
        if let Some(i) = out.windows(marker.len()).position(|w| w == marker) {
            let tail = out.split_off(i + 1);
            out.extend_from_slice(
                b"Report any translation bugs to <https://translationproject.org/team/>\n",
            );
            out.extend_from_slice(&tail);
        }
    }
    out
}

fn usage_full(p: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"Usage: ");
    v.extend_from_slice(p);
    v.extend_from_slice(b" NUMBER[SUFFIX]...\n  or:  ");
    v.extend_from_slice(p);
    v.extend_from_slice(b" OPTION\n");
    v.extend_from_slice(
        concat!(
            "Pause for NUMBER seconds.  SUFFIX may be 's' for seconds (the default),\n",
            "'m' for minutes, 'h' for hours or 'd' for days.  NUMBER need not be an\n",
            "integer.  Given two or more arguments, pause for the amount of time\n",
            "specified by the sum of their values.\n",
            "\n",
            "      --help        display this help and exit\n",
            "      --version     output version information and exit\n",
            "\n",
            "GNU coreutils online help: <https://www.gnu.org/software/coreutils/>\n",
            "Full documentation <https://www.gnu.org/software/coreutils/sleep>\n",
            "or available locally via: info '(coreutils) sleep invocation'\n",
        )
        .as_bytes(),
    );
    with_translation_note_bytes(v)
}

const VERSION: &[u8] = b"sleep (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by Jim Meyering and Paul Eggert.\n";

fn try_help(p: &[u8]) -> ! {
    let mut v = Vec::new();
    v.extend_from_slice(b"Try '");
    v.extend_from_slice(p);
    v.extend_from_slice(b" --help' for more information.\n");
    let _ = io::stderr().write_all(&v);
    std::process::exit(1);
}

fn opt_error(p: &[u8], msg: &[u8]) -> ! {
    let mut v = Vec::new();
    v.extend_from_slice(p);
    v.extend_from_slice(b": ");
    v.extend_from_slice(msg);
    v.push(b'\n');
    let _ = io::stderr().write_all(&v);
    try_help(p);
}

enum Action {
    Run,
    Help,
    Version,
}

/// getopt_long with optstring "" — no short options; only --help and
/// --version long options (with unique-prefix abbreviation).
fn parse_args(args: &[OsString]) -> (Vec<OsString>, Action) {
    let p = prog();
    let mut operands: Vec<OsString> = Vec::new();
    let mut action = Action::Run;
    let mut end_opts = false;

    for arg in args {
        let bytes = arg.as_bytes();
        if end_opts || bytes.is_empty() || bytes[0] != b'-' || bytes == b"-" {
            operands.push(arg.clone());
            continue;
        }
        if bytes == b"--" {
            end_opts = true;
            continue;
        }
        if let Some(body) = bytes.strip_prefix(b"--") {
            let (name, has_eq) = match body.iter().position(|&c| c == b'=') {
                Some(j) => (&body[..j], true),
                None => (body, false),
            };
            let resolved = if name == b"help" {
                Some("help")
            } else if name == b"version" {
                Some("version")
            } else {
                let n = String::from_utf8_lossy(name);
                let c: Vec<&str> = ["help", "version"]
                    .iter()
                    .copied()
                    .filter(|c| c.starts_with(n.as_ref()))
                    .collect();
                if c.len() == 1 {
                    Some(c[0])
                } else if c.is_empty() {
                    None
                } else {
                    // ambiguous (e.g. "--=x" matching both help/version)
                    let mut msg = Vec::new();
                    msg.extend_from_slice(b"option '--");
                    msg.extend_from_slice(body);
                    msg.extend_from_slice(b"' is ambiguous; possibilities: '--help' '--version'");
                    opt_error(&p, &msg);
                }
            };
            match resolved {
                Some(r) => {
                    if has_eq {
                        let mut msg = Vec::new();
                        msg.extend_from_slice(b"option '--");
                        msg.extend_from_slice(r.as_bytes());
                        msg.extend_from_slice(b"' doesn't allow an argument");
                        opt_error(&p, &msg);
                    }
                    if r == "help" {
                        action = Action::Help;
                    } else {
                        action = Action::Version;
                    }
                }
                None => {
                    let mut msg = Vec::new();
                    msg.extend_from_slice(b"unrecognized option '--");
                    msg.extend_from_slice(body);
                    msg.push(b'\'');
                    opt_error(&p, &msg);
                }
            }
            continue;
        }
        // short options: optstring is empty — the first -X is invalid
        // (getopt reports and exits on the first bad char)
        let mut msg = Vec::new();
        msg.extend_from_slice(b"invalid option -- '");
        msg.push(bytes[1]);
        msg.push(b'\'');
        opt_error(&p, &msg);
    }
    (operands, action)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let p = prog();
    let argc = args.len() + 1; // argv[0] counts

    let (operands, action) = parse_args(&args);
    match action {
        Action::Help => {
            let _ = io::stdout().write_all(&usage_full(&p));
            return ExitCode::SUCCESS;
        }
        Action::Version => {
            let _ = io::stdout().write_all(VERSION);
            return ExitCode::SUCCESS;
        }
        Action::Run => {}
    }

    // C checks `argc == 1` — i.e. no arguments at all were given.
    // `sleep --` has argc == 2 and silently sleeps 0.
    if argc == 1 {
        let mut v = Vec::new();
        v.extend_from_slice(p.as_slice());
        v.extend_from_slice(b": missing operand\n");
        let _ = io::stderr().write_all(&v);
        try_help(&p);
    }

    let mut seconds = 0.0f64;
    let mut ok = true;
    for op in &operands {
        match parse_interval(op.as_bytes()) {
            Some(s) => seconds += s,
            None => {
                let mut v = Vec::new();
                v.extend_from_slice(p.as_slice());
                v.extend_from_slice(b": invalid time interval ");
                v.extend_from_slice(&quote_locale(op.as_bytes()));
                v.push(b'\n');
                let _ = io::stderr().write_all(&v);
                ok = false;
            }
        }
    }
    if !ok {
        try_help(&p);
    }

    if let Err(e) = sleep_seconds(seconds) {
        let mut v = Vec::new();
        v.extend_from_slice(p.as_slice());
        v.extend_from_slice(b": cannot read realtime clock: ");
        v.extend_from_slice(e.as_bytes());
        v.push(b'\n');
        let _ = io::stderr().write_all(&v);
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
