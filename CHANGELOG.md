# Changelog

All notable changes to svgward. The format follows Keep a Changelog; versions follow semantic versioning. The
`--json` outputs carry `schema_version`, bumped only when a key is removed, renamed or retyped.

## Unreleased

### Added

- A Rust port in `crates/svgward/` with the same `check`, `fix` and `agent-help` command line, text output, `--json`
  shapes (`schema_version` 1) and exit codes; the Python version stays the shipped one until the switch-over.
- `tests/golden.json`: the Python results for every corpus entry plus 35 parity edge cases; the Rust golden test must
  match it. Decision record `D-261201-rust-port-own-filter`.
- The gate (`just q-check`, CI job `gate`) runs cargo fmt, clippy, the Rust tests and cargo-deny.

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
