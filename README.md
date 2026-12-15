# SigmaOS-sleep

sleep(1)-compatible pause-for-interval tool.

Part of the SigmaOS multi-repository component ecosystem.

## Behaviour

Faithful port of GNU coreutils `sleep`:

- `sleep NUMBER[SUFFIX]...` — pauses for the sum of all operands;
  suffixes `s` (default), `m`, `h`, `d`.
- C `strtod` interval semantics: decimals, hex floats (`0x1p2`),
  exponents, `inf`, leading whitespace; negatives and `nan` rejected.
- Options: `--help`, `--version` only (empty optstring — `-1` is an
  invalid option, not an interval).
- Diagnostics: `missing operand`, per-operand `invalid time interval`
  with locale quoting, `cannot read realtime clock` on nanosleep
  failure; `sleep --` sleeps 0 like the reference.

## Verification

- `cargo build && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
- 14 AAA integration tests; 31/31 differential cases byte-identical
  (stdout+stderr+exit status) vs GNU coreutils `sleep` 9.4.

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
