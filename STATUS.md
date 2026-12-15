# SigmaOS-sleep — Current Working & Connection Status

## Component

- **Name:** SigmaOS-sleep
- **Description:** sleep(1)-compatible pause-for-interval tool
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- Tests: 14 AAA-pattern integration tests under `tests/`.
- Differential verification: 31/31 cases byte-identical (stdout+stderr+exit status) vs GNU coreutils `sleep` 9.4 — interval parsing edge cases, suffixes, getopt diagnostics, --help/--version, `sleep --` quirk.

## Contract

- Provides: `sleep`
- Depends on: —
- Interconnect hook: `tools-sigmaos.sh`
