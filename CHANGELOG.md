# Changelog

All notable changes to svgward. The format follows Keep a Changelog; versions follow semantic versioning. The
`--json` outputs carry `schema_version`, bumped only when a key is removed, renamed or retyped.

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
