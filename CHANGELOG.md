# Changelog

All notable changes to svgward. The format follows Keep a Changelog; versions follow semantic versioning. The
`--json` outputs carry `schema_version`, bumped only when a key is removed, renamed or retyped.

## Unreleased

### Added

- A property test of the sanitiser invariant (`crates/svgward/tests/props.rs`, proptest): generated SVG trees
  with scripts, handlers, external references, CSS imports and nested `foreignObject`; `fix` output must check clean,
  keep none of them and be a fixed point. 256 cases in the gate, `just q-fuzz [cases]` for a long run.

### Changed

- svgward is now a Rust binary (`crates/svgward/`, install with `cargo install --locked --path crates/svgward`) with
  the same `check`, `fix` and `agent-help` command line, text output, `--json` shapes (`schema_version` 1, unchanged)
  and exit codes. The Python package is removed. Decision record `D-261201-rust-port-own-filter`.
- `tests/golden.json` is the behaviour spec: every corpus case with its exact results, first written from the Python
  version (all 60 cases matched; only one parser message text differs). `just q-golden` rewrites it after a rule
  change.
- The gate (`just q-check`, CI job `gate`) is cargo fmt, clippy, the tests, needs.yaml, zizmor and cargo-deny; the
  no-network rule is enforced by clippy (`std::net`) and cargo-deny (network crates) instead of import-linter.
- The `release` workflow builds Linux, macOS and Windows binaries as workflow artifacts (no publish step).
- A parse error's text after `does not parse:` is the new parser's message.

### Fixed

- Nesting deeper than 512 elements is refused instead of crashing; a size of `.` counts as 0 px instead of
  crashing; a file that cannot be written, or an svgo command that cannot start, is a refusal instead of a crash.

## 0.2.0 - 2026-11-26

### Added

- `--json` on `check` and `fix`: one object with `schema_version` 1, `command`, `files` and `summary`.
- `svgward agent-help`: the plain-text contract for AI agents (commands, exit codes, the `--json` shapes).
- `skills/svgward/SKILL.md` (Agent Skills format) and the README "Use with AI agents" section.
- An import contract (import-linter) in the gate: the package imports no network module.

### Changed

- The package is `evocaslab-svgward`; the command stays `svgward`.
- Licence: `MIT OR Apache-2.0` for the code, CC BY 4.0 for the docs; the name and logo are reserved (`TRADEMARKS.md`).

## 0.1.0 - 2026-11-24

### Added

- `svgward check` and `svgward fix` (with `--out`, `--optimize`, `--svgo`): allowlist check and sanitiser for SVG.
