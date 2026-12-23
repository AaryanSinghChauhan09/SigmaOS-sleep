# AGENTS.md — SigmaOS-sleep

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code in `src/main.rs` (`#![forbid(unsafe_code)]`); libc FFI
  confined to `src/lib.rs`.
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.
- Fidelity target: byte-identical observable behaviour vs the reference
  tool where applicable.

## Component notes

- sleep(1)-compatible interval sleeper: faithful port of GNU coreutils
  sleep — libc strtod interval parsing (hex floats, inf/nan, ERANGE,
  leading whitespace), s/m/h/d suffix scaling, per-operand
  "invalid time interval" diagnostics with locale quoting, operand
  summation, getopt_long with empty optstring (only --help/--version),
  `sleep --` argc==2 quirk (sleeps 0, no missing-operand error), and
  xnanosleep with EINTR retry.

## Repository Skill

- Read `.agents/skills/sigmaos-sleep-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
